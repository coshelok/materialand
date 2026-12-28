//! User pin choices are independent of terminal shortcuts and running windows.
use super::*;
impl Shell {
    pub fn load_pins(&mut self) {
        let Some(path) = config::pins_path() else {
            return;
        };
        if let Err(error) = self.load_pins_at(path) {
            tracing::warn!(%error, "could not load dock pins");
        }
    }
    fn load_pins_at(&mut self, path: std::path::PathBuf) -> std::io::Result<()> {
        let pins = config::Pins::load(path, self.pins.ids().to_vec())
            .inspect_err(|error| self.pins.preserve_unreadable(error))?;
        self.pins = pins;
        self.resolve_pins();
        Ok(())
    }
    pub(super) fn resolve_pins(&mut self) {
        self.pinned = self
            .pins
            .ids()
            .iter()
            .filter_map(|id| self.catalog_app(id))
            .collect();
        self.dock_items.take();
    }
    pub fn is_pinned(&self, app: &AppEntry) -> bool {
        self.pins.contains(&app.identity())
    }
    pub fn toggle_pin(&mut self, app: AppEntry) -> std::io::Result<()> {
        let id = app.identity();
        self.pins.toggle(id.clone())?;
        if self.pins.contains(&id) {
            self.pinned.push(app);
        } else {
            self.pinned.retain(|a| a.identity() != id);
        }
        self.dock_cache.clear();
        self.dock_items.take();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_refresh_and_pin_changes_preserve_unreadable_user_pins() {
        let dir =
            std::env::temp_dir().join(format!("materialand-invalid-pins-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pinned-apps");
        let body = r"desktop:editor.desktop\q";
        std::fs::write(&path, body).unwrap();
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        assert!(shell.load_pins_at(path.clone()).is_err());
        let terminal = shell.terminal_app.clone();
        shell.replace_apps(vec![], terminal.clone());
        assert!(shell.toggle_pin(terminal.clone()).is_err());
        assert!(shell.is_pinned(&terminal));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), body);

        std::fs::write(&path, "").unwrap();
        shell.load_pins_at(path).unwrap();
        assert!(!shell.is_pinned(&terminal));
        shell.toggle_pin(terminal.clone()).unwrap();
        assert!(shell.is_pinned(&terminal));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn pin_resolution_survives_restart_and_preserves_uninstalled_desktop_ids() {
        let dir =
            std::env::temp_dir().join(format!("materialand-pin-resolution-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pinned-apps");
        std::fs::write(
            &path,
            "desktop:a.desktop\ndesktop:missing.desktop\ndesktop:b.desktop\n",
        )
        .unwrap();
        let entry = |name: &str| AppEntry {
            name: name.into(),
            exec: "/bin/true".into(),
            icon: "apps".into(),
            terminal: false,
            actions: Default::default(),
            search_terms: Default::default(),
            desktop_id: None,
            desktop_file: Some(format!("/applications/{name}.desktop").into()),
        };
        let (a, b, missing) = (entry("a"), entry("b"), entry("missing"));
        let mut shell = Shell::new(vec![a.clone(), b.clone()], ThemeSpec::default());
        shell.load_pins_at(path.clone()).unwrap();
        assert_eq!(
            shell
                .pinned
                .iter()
                .map(AppEntry::identity)
                .collect::<Vec<_>>(),
            [a.identity(), b.identity()]
        );
        shell.toggle_pin(a.clone()).unwrap();
        let mut restarted = Shell::new(vec![a, b.clone()], ThemeSpec::default());
        restarted.load_pins_at(path.clone()).unwrap();
        assert_eq!(restarted.pinned.len(), 1);
        assert_eq!(restarted.pinned[0].identity(), b.identity());
        restarted.toggle_pin(b).unwrap();
        let mut reinstalled = Shell::new(vec![missing.clone()], ThemeSpec::default());
        reinstalled.load_pins_at(path).unwrap();
        assert_eq!(reinstalled.pinned.len(), 1);
        assert_eq!(reinstalled.pinned[0].identity(), missing.identity());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
