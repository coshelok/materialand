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
            exiting_app_menu: None,
            app_menu_layer: LayerCache::default(),
            app_menu_motion: Spring::responsive(0.).scaled(config::design().motion.menu_speed),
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
            banner: None,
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
            style_motion: Default::default(),
            tile_editor: None,
            brightness_available: false,
            brightness_error: false,
            night_light_available: false,
            quick_settings_open: false,
            power_open: false,
            power_direct: false,
            power_confirm: None,
            power_selection: None,
            night_light_on: false,
            reduce_motion: false,
            clock: "00:00".into(),
            calendar: calendar::Calendar::new(),
            calendar_layer: LayerCache::default(),
            spec,
            using_system_palette: false,
            wallpaper: None,
            previous_wallpaper: None,
            wallpaper_pending: None,
            wallpaper_revision: 0,
            wallpaper_fade: Spring::effects(0.).scaled(config::design().motion.theme_speed),
            topbar_cache: Vec::new(),
            dock_cache: Vec::new(),
            decor_cache: HashMap::new(),
            launcher_layer: LayerCache::default(),
            drawer: Default::default(),
            launcher_scrollbar: LayerCache::default(),
            app_tiles: HashMap::new(),
            qs_layer: LayerCache::default(),
            shade_colors: Default::default(),
            style_previews: None,
            shade_levels: LayerCache::default(),
            volume_preview: None,
            shade_backdrop: LayerCache::default(),
            shade_surface: LayerCache::default(),
            notice_layer: LayerCache::default(),
            notice_drag: None,
            notice_motion: Default::default(),
            notice_stack: Default::default(),
            notice_dots: Default::default(),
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
            power_page: Spring::responsive(1.),
            night_light: Spring::effects(0.0),
            switches: std::array::from_fn(|_| Spring::responsive(0.)),
            slider: Spring::responsive(0.0),
            window_in: HashMap::new(),
            window_out: HashMap::new(),
            window_geometry: HashMap::new(),
            launch_origins: Default::default(),
            starting: None,
            press: HashMap::new(),
            hover_top: None,
            hover_dock: None,
            hover_power: None,
            press_top: None,
            press_dock: None,
            press_tile: None,
            hover_tile: None,
            focus_tile: None,
            press_chip: None,
            press_style: None,
            press_launch: None,
            press_power: None,
            launcher_origin: None,
            qs_origin: None,
            style_images: Default::default(),
            swatches: [None, None],
        }
    }

    pub fn mark_dirty(&mut self) {
        self.shade_colors = Default::default();
        self.wallpaper = None;
        self.previous_wallpaper = None;
        self.wallpaper_fade.snap(0.);
    }
}
