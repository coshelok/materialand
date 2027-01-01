//! XDG application roots and desktop file IDs, shared by startup and live refresh.
use super::*;
use std::{collections::VecDeque, ffi::OsStr};

pub(crate) fn desktop_dirs() -> Vec<PathBuf> {
    data_dirs()
        .into_iter()
        .map(|dir| dir.join("applications"))
        .collect()
}

/// Resolve the same XDG roots for the application list and icon theme lookup.
pub(crate) fn data_dirs() -> Vec<PathBuf> {
    resolve_data_dirs(
        std::env::var_os("XDG_DATA_HOME").as_deref().map(Path::new),
        std::env::var_os("HOME").as_deref().map(Path::new),
        std::env::var_os("XDG_DATA_DIRS").as_deref(),
    )
}

fn resolve_data_dirs(
    data_home: Option<&Path>,
    home: Option<&Path>,
    dirs: Option<&OsStr>,
) -> Vec<PathBuf> {
    let user = data_home
        .filter(|p| p.is_absolute())
        .map(Path::to_owned)
        .or_else(|| home.map(|p| p.join(".local/share")));
    let system = dirs
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsStr::new("/usr/local/share:/usr/share"));
    let mut roots = Vec::new();
    for dir in user.into_iter().chain(std::env::split_paths(system)) {
        if dir.is_absolute() && !roots.contains(&dir) {
            roots.push(dir);
        }
    }
    roots
}

pub fn scan_apps() -> Vec<AppEntry> {
    scan_with_watch(&desktop_dirs(), |_| {})
}

pub(crate) fn scan_with_watch(dirs: &[PathBuf], mut watch: impl FnMut(&Path)) -> Vec<AppEntry> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    let languages = locale_keys(&locale);
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for root in dirs {
        // Visit each root in full before lower-priority roots. Within a root,
        // prefer a literal foo-bar.desktop to foo/bar.desktop and break ties
        // deterministically so equal-name entries never swap on a rescan.
        let mut pending = VecDeque::from([(root.clone(), 0)]);
        while let Some((dir, depth)) = pending.pop_front() {
            watch(&dir);
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut entries: Vec<_> = entries.flatten().collect();
            entries.sort_by_cached_key(|e| e.file_name());
            for entry in entries {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                // Follow individual symlinked exports (e.g. Flatpak) but
                // never descend into symlinked directories or unbounded trees.
                if kind.is_dir() && depth < 16 {
                    pending.push_back((path, depth + 1));
                    continue;
                }
                if path.extension().is_none_or(|ext| ext != "desktop")
                    || !(kind.is_file() || kind.is_symlink() && path.is_file())
                {
                    continue;
                }
                // IDs are persisted as UTF-8. Lossy conversion could let two distinct
                // names claim the same pin and change which command that pin runs.
                let Some(relative) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
                    continue;
                };
                let id = relative.replace('/', "-");
                // A higher-priority Hidden/NoDisplay file still masks the system entry.
                if seen.insert(id.clone()) {
                    if let Some(app) = read_entry(&path, &id, &languages) {
                        apps.push(app);
                    }
                }
            }
        }
    }
    if !seen.contains(SETTINGS_ID) {
        apps.extend(settings_app());
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    apps
}

pub(crate) const SETTINGS_ID: &str = "org.materialand.Settings.desktop";

pub(crate) fn settings_app() -> Option<AppEntry> {
    let exe = std::env::current_exe().ok()?;
    let escaped = exe
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    Some(AppEntry {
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
        search_terms: Default::default(),
        desktop_id: Some(SETTINGS_ID.into()),
        desktop_file: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn catalog_and_icons_share_absolute_priority_order_and_empty_xdg_defaults() {
        let home = Some(Path::new("/user"));
        let relative = Some(Path::new("relative"));
        assert_eq!(
            resolve_data_dirs(relative, home, Some(OsStr::new(""))),
            ["/user/.local/share", "/usr/local/share", "/usr/share"].map(PathBuf::from)
        );
        assert_eq!(
            resolve_data_dirs(
                Some(Path::new("/custom")),
                home,
                Some(OsStr::new("/system:/custom:relative:/other:/system"))
            ),
            ["/custom", "/system", "/other"].map(PathBuf::from)
        );
    }

    #[test]
    fn nested_xdg_ids_mask_lower_roots_and_preserve_the_real_path_for_exec() {
        let base = std::env::temp_dir().join(format!("materialand-xdg-{}", std::process::id()));
        let user = base.join("user");
        let system = base.join("system");
        let missing = base.join("missing");
        fs::create_dir_all(user.join("a")).unwrap();
        fs::create_dir_all(system.join("b")).unwrap();
        let write = |path: PathBuf, name: &str| {
            fs::write(
                path,
                format!("[Desktop Entry]\nExec=editor %k\nName={name}\n"),
            )
            .unwrap();
        };
        use std::os::unix::ffi::OsStrExt;
        write(user.join(OsStr::from_bytes(b"bad\xff.desktop")), "Lossy ID");
        write(system.join("bad\u{fffd}.desktop"), "Exact ID");
        write(user.join("a/editor.desktop"), "Editor");
        write(system.join("a-editor.desktop"), "Lower priority");
        write(system.join("b/editor.desktop"), "Other");
        write(system.join("b/hidden.desktop"), "Hidden");
        fs::write(
            user.join("b-hidden.desktop"),
            "[Desktop Entry]\nHidden=true\n",
        )
        .unwrap();
        write(system.join("b/flat.desktop"), "Nested collision");
        write(system.join("b-flat.desktop"), "Flat");
        write(base.join("export"), "Export");
        symlink(base.join("export"), user.join("link.desktop")).unwrap();
        symlink(&user, user.join("a/loop")).unwrap();
        symlink("/dev/null", user.join("null.desktop")).unwrap();
        let large = fs::File::create(user.join("huge.desktop")).unwrap();
        large.set_len(1024 * 1024 + 1).unwrap();
        let roots = [user.clone(), missing.clone(), system.clone()];
        let mut watched = Vec::new();
        let apps = scan_with_watch(&roots, |path| watched.push(path.to_path_buf()));
        assert_eq!(
            watched,
            [
                user.clone(),
                user.join("a"),
                missing,
                system.clone(),
                system.join("b")
            ]
        );
        assert_eq!(apps, scan_with_watch(&roots, |_| {}));
        fs::remove_dir_all(&base).unwrap();

        let by_name = |name| apps.iter().find(|app| app.name == name).unwrap();
        assert_eq!(apps.len(), 6); // five visible entries and built-in Settings
        assert_eq!(
            by_name("Exact ID").identity(),
            "desktop:bad\u{fffd}.desktop"
        );
        let editor = by_name("Editor");
        assert_eq!(editor.identity(), "desktop:a-editor.desktop");
        assert!(editor.matches_desktop_id("a-editor"));
        assert!(!editor.matches_desktop_id("editor"));
        assert_eq!(
            editor.command()[1],
            user.join("a/editor.desktop").to_str().unwrap()
        );
        assert_eq!(by_name("Other").identity(), "desktop:b-editor.desktop");
        assert_eq!(by_name("Flat").identity(), "desktop:b-flat.desktop");
        assert_eq!(by_name("Export").identity(), "desktop:link.desktop");
    }
}
