//! Application discovery and desktop-entry parsing.
use super::*;
mod discovery;
mod entry;
pub use discovery::scan_apps;
pub(crate) use discovery::{data_dirs, desktop_dirs, scan_with_watch, settings_app, SETTINGS_ID};
use entry::{locale_keys, read_entry};

#[cfg(test)]
pub(super) fn parse_desktop(path: &Path) -> Option<AppEntry> {
    read_entry(path, path.file_name()?.to_str()?, &[])
}

// Limit expansion separately from file size. Repeated %c/%i/%k in a small
// desktop file can otherwise amplify a single long value into gigabytes.
const MAX_FIELD_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopAction {
    pub name: String,
    pub(crate) args: Vec<String>,
}

/// A launchable application parsed from a `.desktop` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
    pub actions: std::sync::Arc<[DesktopAction]>,
    /// Search aliases from public desktop metadata. Never include command arguments.
    pub search_terms: std::sync::Arc<[String]>,
    /// Relative desktop ID, with directory separators replaced by hyphens.
    pub desktop_id: Option<String>,
    /// Originating desktop-entry file, used by the `%k` Exec field code.
    pub desktop_file: Option<PathBuf>,
}

impl AppEntry {
    /// Command line to spawn: desktop-entry split (quotes/escapes aware),
    /// field codes (`%U`, `%f`, `%%`, ...) stripped.
    pub fn command(&self) -> Vec<String> {
        let mut bytes = MAX_FIELD_BYTES;
        split_exec(
            &self.exec,
            &self.name,
            &self.icon,
            self.desktop_file.as_deref(),
            &mut bytes,
        )
        .unwrap_or_default()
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

/// Map an application id / title / icon name to a Material Symbols icon name.
pub fn icon_for_key(key: &str) -> &'static str {
    let k = key.to_lowercase();
    // Explicit Material names must survive category inference unchanged.
    // Desktop icon-theme paths still fall through to the heuristics below.
    match k.as_str() {
        "headphones" => return "headphones",
        "computer" => return "computer",
        "tune" => return "tune",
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
    } else if has("music") || has("aimp") || has("spotify") || has("audio") || has("player") {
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
