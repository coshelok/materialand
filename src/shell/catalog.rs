//! Replace desktop entries between frames, retaining user choices by desktop ID.
use super::*;
use crate::graphics::app_icons::AppIcons;

impl Shell {
    pub(super) fn catalog_app(&self, id: &str) -> Option<AppEntry> {
        self.apps
            .iter()
            .chain(std::iter::once(&self.terminal_app))
            .find(|app| app.identity() == id)
            .cloned()
    }

    pub(crate) fn replace_apps(&mut self, apps: Vec<AppEntry>, terminal: AppEntry) {
        // A release from the old catalog must never activate the new occupant
        // of a slot or fall through to the launcher's dismiss-on-scrim path.
        self.consume_menu_release |= self.press_search.is_some()
            || self.press_launch.is_some()
            || self.press_dock.is_some()
            || self.home.pressed.is_some()
            || self.dragged_identity.is_some()
            || self
                .app_menu
                .as_ref()
                .is_some_and(|menu| menu.pressed.is_some());
        self.press_dock = None;
        self.home.pressed = None;
        self.app_menu = None;
        self.finish_app_menu_motion();
        self.dragged_identity = None;
        self.home.drop_hint = None;
        self.home.remove_target = false;
        self.hover_dock = None;
        self.press.retain(|key, _| {
            !matches!(
                key,
                PressKey::Home(_) | PressKey::Dock(_) | PressKey::Timer | PressKey::Player
            )
        });
        let selected = self.selected_item().and_then(|item| match item {
            SearchItem::App(i) => {
                let id = self.apps.get(i)?.identity();
                apps.iter()
                    .position(|app| app.identity() == id)
                    .map(SearchItem::App)
            }
            other => Some(other),
        });
        self.reset_launcher_scroll();
        self.search_source = None;
        self.launcher_layer.clear();
        let ready = self.drawer.prepared.is_some();
        self.drawer = Default::default();
        self.drawer.prepared = ready.then_some((0, 0));

        self.apps = apps;
        self.refresh_results(selected);
        self.terminal = terminal.command();
        self.terminal_app = terminal;
        let defaults = android::default_pins(&self.apps, &self.terminal_app);
        self.pins
            .update_defaults(defaults.iter().map(AppEntry::identity).collect());
        self.resolve_pins();
        self.resolve_home_apps();
        self.sync_notice_dots();
    }

    pub(crate) fn set_app_icons(&mut self, icons: AppIcons) {
        // Even a desktop entry whose Icon= did not change may now resolve
        // to different pixels. Icon-only updates leave live controls intact.
        self.app_icons = icons;
        if self.app_menu.is_some() {
            self.app_menu_layer.clear();
        }
        self.app_tiles.clear();
        self.drawer.prepared = Some((0, 0));
        self.search_rows.clear();
        self.drag_icon = None;
        self.overview_cards.clear();
        self.overview_header.clear();
        self.statusbar_cache.clear();
        self.decor_cache.clear();
        self.dock_cache.clear();
        self.notice_layer.clear();
        self.notice_stack = Default::default();
        self.qs_layer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(name: &str, id: &str) -> AppEntry {
        AppEntry {
            name: name.into(),
            desktop_file: Some(format!("/applications/{id}.desktop").into()),
            desktop_id: None,
            exec: "/bin/true".into(),
            icon: String::new(),
            actions: Default::default(),
            terminal: false,
            search_terms: Default::default(),
        }
    }

    #[test]
    fn catalog_rebinds_shortcuts_and_invalidates_only_stale_input_and_results() {
        let old = app("Draft", "editor");
        let second = app("Drawing", "paint");
        let mut shell = Shell::new(vec![old.clone(), second.clone()], ThemeSpec::default());
        let terminal = shell.terminal_app.clone();
        shell.toggle_pin(old.clone()).unwrap();
        shell.place_home_app(old.clone(), 5).unwrap();
        let tile = shell.home_tile_rect(1920., 1080., 0);
        shell.launcher_open = true;
        shell.launcher_push('D');
        shell.set_scope(Scope::Apps);
        assert_eq!(shell.result_app(0), Some(&old));
        shell.launcher_selection = Some(0);
        shell.press_launch = Some(0);
        shell.set_app_icons(Default::default());
        assert_eq!(shell.launcher_selection, Some(0));
        assert_eq!(shell.press_launch, Some(0));
        shell.replace_apps(vec![second.clone(), old.clone()], terminal.clone());
        assert_eq!(shell.launcher_selection, Some(1));
        assert_eq!(shell.result_app(1), Some(&old));
        assert!(shell.consume_menu_release);
        assert_eq!(shell.press_launch, None);
        shell.consume_menu_release = false;
        shell.press_launch = Some(1);
        shell.replace_apps(vec![second.clone()], terminal.clone());
        assert!(shell.consume_menu_release);
        assert_eq!(shell.press_launch, None);
        assert_eq!(shell.launcher_selection, None);
        assert_eq!(shell.launcher_query, "D");
        assert_eq!(shell.scope(), Scope::Apps);
        assert_eq!(shell.result_app(0), Some(&second));
        assert!(shell.home.apps.is_empty());
        assert!(!shell.pinned.contains(&old));
        assert!(shell.is_pinned(&old) && shell.is_on_home(&old));
        shell.consume_menu_release = false;
        shell.open_app_menu(second.clone(), (10., 10.).into(), vec![]);
        shell.app_menu.as_mut().unwrap().pressed = Some(0);
        let mut new = app("Drafts", "editor");
        new.exec = "/bin/false".into();
        shell.replace_apps(vec![new.clone(), second], terminal);
        assert!(shell.app_menu.is_none() && shell.consume_menu_release);
        assert_eq!(shell.result_app(0), Some(&new));
        assert_eq!(shell.home.apps, [new.clone()]);
        assert_eq!(shell.pinned.last(), Some(&new));
        assert_eq!(shell.home_tile_rect(1920., 1080., 0), tile);
    }

    #[test]
    fn catalog_follows_terminal_changes_until_user_chooses_empty_dock() {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        let term = app("Terminal", "term");
        shell.replace_apps(vec![term.clone()], term.clone());
        assert_eq!(shell.pinned, std::slice::from_ref(&term));
        shell.toggle_pin(term).unwrap();
        let better = app("Kitty", "kitty");
        shell.replace_apps(vec![better.clone()], better);
        assert!(shell.pinned.is_empty());
    }
}
