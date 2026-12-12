//! Application discovery and desktop-entry parsing.
use super::*;
#[derive(Clone, Debug)]
pub struct DesktopAction {
    pub name: String,
    pub(crate) args: Vec<String>,
}

/// A launchable application parsed from a `.desktop` file.
#[derive(Clone, Debug)]
pub struct AppEntry {
    pub name: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
    pub actions: std::sync::Arc<[DesktopAction]>,
    /// Originating desktop-entry file, used by the `%k` Exec field code.
    pub desktop_file: Option<PathBuf>,
}

impl AppEntry {
    /// Command line to spawn: desktop-entry split (quotes/escapes aware),
    /// field codes (`%U`, `%f`, `%%`, ...) stripped.
    pub fn command(&self) -> Vec<String> {
        split_exec(
            &self.exec,
            &self.name,
            &self.icon,
            self.desktop_file.as_deref(),
        )
    }
    pub fn command_in_terminal(&self, terminal: &[String]) -> Vec<String> {
        self.wrap_command(self.command(), terminal)
    }
    pub fn action_command(&self, index: usize, terminal: &[String]) -> Option<Vec<String>> {
        Some(self.wrap_command(self.actions.get(index)?.args.clone(), terminal))
    }
    fn wrap_command(&self, args: Vec<String>, terminal: &[String]) -> Vec<String> {
        if self.terminal {
            super::terminal::wrap(terminal, args)
        } else {
            args
        }
    }
}

pub(super) fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let data_home = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty());
    if let Some(data_home) = data_home {
        dirs.push(PathBuf::from(data_home).join("applications"));
    } else if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }

    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    for dir in data_dirs.split(':').filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(dir).join("applications"));
    }
    dirs
}

/// Check whether a `TryExec` binary is visible in PATH or is an executable path.
pub(super) fn executable_available(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let is_executable = |path: &Path| {
        std::fs::metadata(path)
            .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    };
    if program.contains('/') {
        return is_executable(Path::new(program));
    }
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|dir| is_executable(&dir.join(program))))
        .unwrap_or(false)
}

/// Scan applications using XDG precedence: user entries override system entries
/// with the same desktop-file ID.
pub fn scan_apps() -> Vec<AppEntry> {
    let mut apps = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for dir in desktop_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let id = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if !seen_ids.insert(id) {
                continue;
            }
            if let Some(app) = parse_desktop(&path) {
                apps.push(app);
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let escaped = exe
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%");
        apps.push(AppEntry {
            name: "Materialand Settings".into(),
            exec: format!("\"{escaped}\" --settings"),
            icon: "preferences-system".into(),
            terminal: false,
            actions: [DesktopAction {
                name: "Sound".into(),
                args: vec![
                    exe.to_string_lossy().into_owned(),
                    "--sound-settings".into(),
                ],
            }]
            .into(),
            desktop_file: Some("org.materialand.Settings.desktop".into()),
        });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

pub(super) fn parse_desktop(path: &Path) -> Option<AppEntry> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut action_ids = "";
    let mut name = None;
    let mut exec = None;
    let mut icon = String::new();
    let mut terminal = false;
    let mut hidden = false;
    let mut try_exec: Option<String> = None;

    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "Name" if name.is_none() => name = Some(value.to_string()),
            "Exec" => exec = Some(value.to_string()),
            "Actions" => action_ids = value,
            "Icon" => icon = value.to_string(),
            "Terminal" => terminal = value.eq_ignore_ascii_case("true"),
            "TryExec" => try_exec = Some(value.to_string()),
            "NoDisplay" | "Hidden" if value.eq_ignore_ascii_case("true") => {
                hidden = true;
            }
            _ => {}
        }
    }

    if hidden {
        return None;
    }
    if try_exec
        .as_deref()
        .is_some_and(|program| !executable_available(program))
    {
        return None;
    }
    let name = name?;
    let exec = exec?;
    if split_exec(&exec, &name, &icon, Some(path)).is_empty() {
        return None;
    }
    let actions = parse_actions(&text, action_ids, &name, &icon, path);
    Some(AppEntry {
        name,
        exec,
        icon,
        terminal,
        actions,
        desktop_file: Some(path.to_path_buf()),
    })
}

/// Only groups named by the main entry can become actions. Resolve Exec at
/// catalog load so opening a context menu never reads files on the input path.
fn parse_actions(
    text: &str,
    ids: &str,
    app: &str,
    icon: &str,
    path: &Path,
) -> std::sync::Arc<[DesktopAction]> {
    if ids.is_empty() {
        return Default::default();
    }
    #[derive(Default)]
    struct Group<'a> {
        name: &'a str,
        exec: &'a str,
        icon: Option<&'a str>,
    }
    let mut groups = std::collections::HashMap::<&str, Group>::new();
    let mut group = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            group = line
                .strip_prefix("[Desktop Action ")
                .and_then(|id| id.strip_suffix(']'))
                .map(|id| groups.entry(id).or_default());
        } else if let (Some(action), Some((key, value))) =
            (group.as_deref_mut(), line.split_once('='))
        {
            match key.trim() {
                "Name" => action.name = value.trim(),
                "Exec" => action.exec = value.trim(),
                "Icon" => action.icon = Some(value.trim()),
                _ => {}
            }
        }
    }
    ids.split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter_map(|id| {
            let group = groups.remove(id)?;
            if group.name.is_empty() || group.exec.is_empty() {
                return None;
            }
            let args = split_exec(group.exec, app, group.icon.unwrap_or(icon), Some(path));
            (!args.is_empty()).then(|| DesktopAction {
                name: group.name.to_owned(),
                args,
            })
        })
        .collect()
}

/// Map an application id / title / icon name to a Material Symbols icon name.
pub fn icon_for_key(key: &str) -> &'static str {
    let k = key.to_lowercase();
    // Explicit Material names must survive category inference unchanged.
    // Desktop icon-theme paths still fall through to the heuristics below.
    match k.as_str() {
        "description" => return "description",
        "movie" => return "movie",
        "map" => return "map",
        "schedule" => return "schedule",
        "person" => return "person",
        "photo_camera" => return "photo_camera",
        "download" => return "download",
        "mic" => return "mic",
        "help" => return "help",
        "palette" => return "palette",
        "edit" => return "edit",
        "lock" => return "lock",
        "cloud" => return "cloud",
        "menu_book" => return "menu_book",
        "wifi" => return "wifi",
        "accessibility" => return "accessibility",
        _ => {}
    }
    let has = |s: &str| k.contains(s);
    if has("terminal")
        || has("foot")
        || has("kitty")
        || has("alacritty")
        || has("wezterm")
        || has("konsole")
    {
        "terminal"
    } else if has("firefox")
        || has("chrome")
        || has("chromium")
        || has("browser")
        || has("webkit")
        || k == "public"
    {
        "public"
    } else if has("code") || has("editor") || has("nvim") || has("vim") || has("emacs") {
        "code"
    } else if has("music") || has("spotify") || has("audio") || has("player") {
        "music_note"
    } else if has("photo") || has("image") || has("gimp") || has("inkscape") || has("viewer") {
        "photo"
    } else if has("video") || has("vlc") || has("mpv") {
        "movie"
    } else if has("settings") || has("control") || has("config") || has("tweaks") {
        "settings"
    } else if has("files") || has("nautilus") || has("thunar") || has("dolphin") || has("folder") {
        "folder"
    } else if has("mail") || has("thunderbird") || has("evolution") {
        "mail"
    } else if has("calc") {
        "calculate"
    } else if has("game") || has("steam") {
        "sports_esports"
    } else if has("disk") || has("system") || has("monitor") {
        "monitor"
    } else if has("doc") || has("writer") || has("office") || has("word") {
        "description"
    } else if has("calendar") {
        "calendar_month"
    } else if has("chat") || k == "messages" || has("discord") || has("telegram") || has("slack") {
        "chat"
    } else {
        "apps"
    }
}
