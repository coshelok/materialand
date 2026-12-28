//! Model.
use super::*;

impl Shell {
    /// Static test and preview sessions have no background catalog worker.
    #[cfg(test)]
    pub fn new(apps: Vec<AppEntry>, spec: ThemeSpec) -> Self {
        let mut shell = Self::new_pending_icons(apps, spec);
        shell.app_icons = crate::graphics::app_icons::AppIcons::load(&shell.apps);
        shell
    }

    pub fn new_pending_icons(apps: Vec<AppEntry>, spec: ThemeSpec) -> Self {
        let terminal_app = config::select_terminal(&apps);
        let terminal = terminal_app.command();
        let pinned = android::default_pins(&apps, &terminal_app);
        let pins = config::Pins::initial(pinned.iter().map(AppEntry::identity).collect());

        Shell {
            decoration_controls: Default::default(),
            app_icons: Default::default(),
            apps,
            overview_cards: HashMap::new(),
            overview_header: LayerCache::default(),
            recent_actions: LayerCache::default(),
            recent_backdrop: LayerCache::default(),
            home: home::Home::new(),
            pinned,
            terminal_app,
            pins,
            dock_motion: Default::default(),
            home_taskbar: false,
            home_active: true,
            recents_visible: false,
            home_visibility: Spring::effects(1.0),
            taskbar_surface: Spring::effects(0.0),
            terminal,
            app_menu: None,
            consume_menu_release: false,
            launcher_open: false,
            filtered: Default::default(),
            search_windows: Vec::new(),
            search_rows: Default::default(),
            search_scope: Scope::All,
            press_search: None,
            hover_result: None,
            search_source: None,
            launcher_selection: None,
            dock_items: Default::default(),
            launcher_query: String::new(),
            brightness_open: false,
            desktop_tiles: Default::default(),
            status_revision: 0,
            sound: Default::default(),
            player: None,
            player_layer: LayerCache::default(),
            media_revision: 0,
            system_status: Default::default(),
            notifications: Default::default(),
            notifications_open: false,
            launch_error: None,
            statusbar_cache: LayerCache::default(),
            navigation_handle: LayerCache::default(),
            navigation_pressed: None,
            navigation_hover: None,
            shade_scroll: 0.0,
            shade_scroll_motion: Spring::effects(0.0),
            shade_scroll_target: 0.0,
            dragged_identity: None,
            shortcut_error: None,
            appearance_error: None,
            drag_icon: None,
            split_handle: Vec::new(),
            connection_page: None,
            appearance_page: false,
            brightness_available: false,
            brightness_error: false,
            night_light_available: false,
            quick_settings_open: false,
            power_open: false,
            night_light_on: false,
            reduce_motion: false,
            clock: "00:00".into(),
            calendar: calendar::Calendar::new(),
            calendar_layer: LayerCache::default(),
            spec,
            wallpaper: None,
            topbar_cache: Vec::new(),
            dock_cache: Vec::new(),
            decor_cache: HashMap::new(),
            launcher_layer: LayerCache::default(),
            drawer: Default::default(),
            launcher_scrollbar: LayerCache::default(),
            app_tiles: HashMap::new(),
            qs_layer: LayerCache::default(),
            shade_levels: LayerCache::default(),
            volume_preview: None,
            shade_backdrop: LayerCache::default(),
            shade_surface: LayerCache::default(),
            notice_layer: LayerCache::default(),
            notice_drag: None,
            notice_scroll: Spring::effects(0.0),
            notice_scroll_target: 0.0,
            brightness_layer: LayerCache::default(),
            power_layer: LayerCache::default(),
            scrim_cache: None,
            frame_epoch: 0,
            cursor_cache: None,
            launcher: if tablet_mode() {
                Spring::at(
                    0.0,
                    config::design().motion.sheet_stiffness,
                    config::design().motion.sheet_damping,
                )
            } else {
                Spring::spatial(0.0)
            },
            launcher_scroll: Spring::effects(0.0),
            launcher_scroll_target: 0.0,
            brightness: Spring::spatial(0.0),
            quick_settings: if tablet_mode() {
                Spring::at(
                    0.0,
                    config::design().motion.sheet_stiffness,
                    config::design().motion.sheet_damping,
                )
            } else {
                Spring::spatial(0.0)
            },
            power: Spring::spatial(0.0),
            night_light: Spring::effects(0.0),
            // Light surfaces make the pastel containers the default appearance.
            switches: [
                Spring::spatial(0.0),
                Spring::spatial(0.0),
                Spring::spatial(0.0),
                Spring::spatial(0.0),
                Spring::spatial(0.0),
                Spring::spatial(0.0),
            ],
            slider: Spring::spatial(0.0),
            window_in: HashMap::new(),
            window_out: HashMap::new(),
            window_geometry: HashMap::new(),
            launch_origins: Default::default(),
            press: HashMap::new(),
            hover_top: None,
            hover_dock: None,
            hover_power: None,
            press_top: None,
            press_dock: None,
            press_tile: None,
            press_chip: None,
            press_launch: None,
            press_power: None,
            launcher_origin: None,
            qs_origin: None,
            swatches_dark: None,
            swatches_light: None,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.wallpaper = None;
    }
}
