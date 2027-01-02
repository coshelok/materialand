//! Typed view of config/default.toml; defaults are declared only in that file.
use crate::style::TextStyle;
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    #[serde(skip)]
    pub image: Option<std::sync::Arc<crate::theme::WallpaperImage>>,
    pub schema_version: u32,
    pub android: Android,
    pub appearance: Appearance,
    pub shape: Shape,
    pub state: State,
    pub motion: Motion,
    /// Accepted when reading configurations saved before spring-only motion.
    pub easing: Option<Easing>,
    pub window: Window,
    pub topbar: Topbar,
    pub dock: Dock,
    pub floating_dock: FloatingDock,
    pub launcher: Launcher,
    pub apps: Apps,
    pub home: Home,
    pub panels: Panels,
    pub shadow: Shadow,
    pub brightness: Brightness,
    pub power: Power,
    pub quick_settings: QuickSettings,
    pub switch: Switch,
    pub calendar: Calendar,
    pub wallpaper: Wallpaper,
    pub cursor: Cursor,
    pub typography: Typography,
    pub colors: Colors,
    pub app_menu: AppMenu,
    pub fonts: Fonts,
    pub input: Input,
    pub navigation: Navigation,
    pub shortcuts: BTreeMap<String, String>,
    pub notifications: NotificationSettings,
    pub smart_dock: SmartDock,
    pub statusbar: Statusbar,
    pub shade: Shade,
    pub overview: Overview,
    pub split: Split,
    pub drag: Drag,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Android {
    pub tiles: Vec<QuickAction>,
    pub compact_tiles: Vec<QuickAction>,
    pub tile_columns: usize,
    pub navigation: String,
    pub clock: String,
    pub show_timer: bool,
    pub show_player: bool,
    pub wallpaper: String,
    pub language: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub touchpad: Touchpad,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Touchpad {
    pub tap_to_click: bool,
    pub tap_drag: bool,
    pub drag_lock: bool,
    pub disable_while_typing: bool,
    pub kinetic_scroll: bool,
    pub scroll_friction: f32,
    pub swipe_distance: f32,
    pub invert_scroll: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    pub wallpaper_mode: String,
    pub wallpaper_x: f32,
    pub wallpaper_y: f32,
    pub palette_source: String,
    pub color_mode: String,
    pub theme: String,
    pub variant: String,
    pub seed: String,
    pub wallpaper: String,
    pub reduce_motion: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub medium: f32,
    pub large: f32,
    pub extra_large: f32,
    pub extra_extra_large: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub hover: f32,
    pub pressed: f32,
    pub ripple: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub preset: String,
    pub bounce: f32,
    pub speed: f32,
    pub large_speed: f32,
    pub interaction_speed: f32,
    pub effects_speed: f32,
    pub launcher_speed: f32,
    pub shade_speed: f32,
    pub menu_speed: f32,
    pub dock_speed: f32,
    pub widget_speed: f32,
    pub notification_speed: f32,
    pub theme_speed: f32,

    pub sheet_stiffness: f32,
    pub sheet_damping: f32,
    pub spatial_stiffness: f32,
    pub spatial_damping: f32,
    pub responsive_stiffness: f32,
    pub responsive_damping: f32,
    pub effects_stiffness: f32,
    pub effects_damping: f32,
    pub window_stiffness: f32,
    pub window_damping: f32,
    pub ripple_duration: f32,
    pub reveal_duration: Option<f32>,
    pub theme_duration: Option<f32>,
    pub overshoot_limit: f32,
    pub panel_initial_scale: f32,
    pub settings_initial_scale: f32,
    pub window_initial_scale: f32,
    pub window_initial_alpha: f32,
    pub window_alpha_gain: f32,
    pub window_close_shrink: f32,
    pub home_offset: f32,
    pub calendar_offset: f32,
    pub press_scale: f32,
    pub ripple_radius_ratio: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Easing {
    pub standard_decelerate: Option<[f32; 4]>,
    pub emphasized_decelerate: Option<[f32; 4]>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub width: f32,
    pub height: f32,
    pub cascade_step: f32,
    pub titlebar_height: f32,
    pub border: f32,
    pub button_radius: f32,
    pub button_hit_radius: f32,
    pub button_gap: f32,
    pub button_margin: f32,
    pub resize_band: f32,
    pub focused_tint: f32,
    pub inactive_tint: f32,
    pub workspace_bottom_gap: f32,
    pub control_radius: f32,
    pub control_icon: f32,
    pub maximize_icon: f32,
    pub app_icon_x: f32,
    pub app_icon_size: f32,
    pub title_x: f32,
    pub title_right_padding: f32,
    pub inactive_title_alpha: f32,
    pub initial_spare_width: f32,
    pub initial_spare_height: f32,
    pub spawn_x: f32,
    pub spawn_gap: f32,
    pub edge_margin: f32,
    pub cascade_count: usize,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topbar {
    pub background_alpha: f32,
    pub height: f32,
    pub margin: f32,
    pub icon_gap: f32,
    pub button_inset: f32,
    pub home_icon_size: f32,
    pub status_icon_size: f32,
    pub button_fill_scale: f32,
    pub clock_gap: f32,
    pub clock_width: f32,
    pub clock_height: f32,
    pub clock_offset_y: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dock {
    pub height: f32,
    pub margin: f32,
    pub icon_size: f32,
    pub gap: f32,
    pub padding: f32,
    pub glyph_size: f32,
    pub indicator_active_width: f32,
    pub indicator_width: f32,
    pub indicator_height: f32,
    pub indicator_bottom: f32,
    pub indicator_radius: f32,
    pub feedback_padding: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloatingDock {
    pub tint_mix: f32,
    pub background_alpha: f32,
    pub shadow_padding: f32,
    pub shadow_spread: f32,
    pub outline_alpha: f32,
    pub outline_width: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launcher {
    pub show_labels: bool,
    pub fullscreen: bool,
    pub max_columns: usize,
    pub width: f32,
    pub max_height: f32,
    pub min_width: f32,
    pub min_height: f32,
    pub margin_x: f32,
    pub margin_y: f32,
    pub offset_y: f32,
    pub tile_size: f32,
    pub search_height: f32,
    pub search_inset_x: f32,
    pub search_inset_y: f32,
    pub grid_gap: f32,
    pub grid_padding: f32,
    pub grid_header_height: f32,
    pub bottom_padding: f32,
    pub shadow_spread: f32,
    pub shadow_extra_padding: f32,
    pub scrim_alpha: f32,
    pub outline_width: f32,
    pub outline_alpha: f32,
    pub handle_width: f32,
    pub handle_height: f32,
    pub handle_y: f32,
    pub search_icon_x: f32,
    pub search_icon_size: f32,
    pub search_label_x: f32,
    pub section_label_x: f32,
    pub section_label_y: f32,
    pub scrollbar_min_height: f32,
    pub scrollbar_right: f32,
    pub scrollbar_width: f32,
    pub scrollbar_alpha: f32,
    pub empty_label_y: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Apps {
    pub icon_shape: String,
    pub label_size: f32,
    pub themed_icons: bool,
    pub medallion_radius: f32,
    pub icon_center_y: f32,
    pub glyph_size: f32,
    pub label_y: f32,
    pub label_max_chars: usize,
    pub secondary_icons: Vec<String>,
    pub tertiary_icons: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Home {
    pub show_search: bool,
    pub show_labels: bool,
    pub clock_side: String,
    pub timer_first: bool,
    pub show_clock: bool,
    pub show_date: bool,
    pub max_rows: usize,
    pub max_columns: usize,
    pub widget_width: f32,
    pub widget_height: f32,
    pub widget_top: f32,
    pub widget_gap: f32,
    pub widget_radius: f32,
    pub search_width: f32,
    pub search_height: f32,
    pub search_bottom: f32,
    pub page_dot_radius: f32,
    pub page_dot_gap: f32,
    pub top_gap: f32,
    pub bottom_gap: f32,
    pub margin_x: f32,
    pub max_width: f32,
    pub compact_threshold: f32,
    pub hero_height: f32,
    pub compact_hero_height: f32,
    pub footer_height: f32,
    pub cell_width: f32,
    pub cell_height: f32,
    pub tile_height: f32,
    pub tile_offset_y: f32,
    pub page_gap: f32,
    pub nav_bottom: f32,
    pub nav_offset: f32,
    pub nav_width: f32,
    pub nav_height: f32,
    pub nav_radius: f32,
    pub nav_icon_size: f32,
    pub label_offset_y: f32,
    pub clock_x: f32,
    pub clock_size: f32,
    pub compact_clock_size: f32,
    pub clock_line_height: f32,
    pub date_y: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panels {
    pub edge_inset: f32,
    pub viewport_margin: f32,
    pub bottom_gap: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub padding: f32,
    pub spread: f32,
    pub layers: usize,
    pub inner_alpha: f32,
    pub outer_alpha: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brightness {
    pub width: f32,
    pub height: f32,
    pub track_left: f32,
    pub track_right: f32,
    pub icon_x: f32,
    pub icon_size: f32,
    pub center_y_offset: f32,
    pub label_y: f32,
    pub track_height: f32,
    pub minimum_fill: f32,
    pub handle_height: f32,
    pub handle_growth: f32,
    pub handle_width: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Power {
    pub width: f32,
    pub row_height: f32,
    pub row_gap: f32,
    pub padding: f32,
    pub icon_x: f32,
    pub icon_size: f32,
    pub label_x: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickSettings {
    pub width: f32,
    pub height: f32,
    pub min_height: f32,
    pub padding: f32,
    pub title_y: f32,
    pub subtitle_y: f32,
    pub tile_top: f32,
    pub tile_height: f32,
    pub tile_gap: f32,
    pub chip_height: f32,
    pub chip_gap: f32,
    pub chips_y: f32,
    pub chip_margin: f32,
    pub chip_bottom_gap: f32,
    pub tile_tint: f32,
    pub tile_radius: f32,
    pub tile_active_radius_growth: f32,
    pub tile_press_radius_growth: f32,
    pub icon_x: f32,
    pub icon_y: f32,
    pub icon_radius: f32,
    pub icon_alpha: f32,
    pub icon_size: f32,
    pub label_x: f32,
    pub label_y: f32,
    pub status_y: f32,
    pub switch_y: f32,
    pub palette_title_gap: f32,
    pub swatch_first_x: f32,
    pub swatch_gap: f32,
    pub swatch_radius: f32,
    pub chip_label_x: f32,
    pub chip_label_padding: f32,
    pub chip_outline_width: f32,
    pub chip_outline_alpha: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Switch {
    pub width: f32,
    pub height: f32,
    pub stroke: f32,
    pub handle_off_radius: f32,
    pub handle_on_radius: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    pub width: f32,
    pub height: f32,
    pub padding: f32,
    pub heading_y: f32,
    pub time_y: f32,
    pub time_size: f32,
    pub time_height: f32,
    pub date_y: f32,
    pub zone_y: f32,
    pub month_y: f32,
    pub nav_y: f32,
    pub nav_width: f32,
    pub nav_height: f32,
    pub nav_right: f32,
    pub nav_gap: f32,
    pub nav_icon_size: f32,
    pub grid_padding: f32,
    pub weekdays_y: f32,
    pub first_day_y: f32,
    pub reserved_height: f32,
    pub min_row_height: f32,
    pub max_row_height: f32,
    pub today_radius_ratio: f32,
    pub today_radius: f32,
    pub day_label_offset: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wallpaper {
    pub primary_mix_dark: f32,
    pub primary_mix_light: f32,
    pub tertiary_mix: f32,
    pub petal_mix_dark: f32,
    pub petal_mix_light: f32,
    pub glow_one: [f32; 4],
    pub glow_two: [f32; 4],
    pub petal: [f32; 14],
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub size: f32,
    pub outline_width: f32,
    pub stroke_width: f32,
    pub fill_light: String,
    pub fill_dark: String,
    pub outline_light: String,
    pub outline_dark: String,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    pub title_medium: TextStyle,
    pub headline_small: TextStyle,
    pub title_small: TextStyle,
    pub label_large: TextStyle,
    pub label_medium: TextStyle,
    pub label_small: TextStyle,
    pub body_large: TextStyle,
    pub body_medium: TextStyle,
    pub body_small: TextStyle,
    pub focused_title: TextStyle,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    pub light: BTreeMap<String, String>,
    pub dark: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppMenu {
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub row_inset: f32,
    pub row_y: f32,
    pub home_row_y: f32,
    pub row_height: f32,
    pub title_x: f32,
    pub title_y: f32,
    pub icon_x: f32,
    pub icon_size: f32,
    pub label_x: f32,
    pub label_y: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fonts {
    pub family: String,
    pub symbols: String,
    pub scale: f32,
    pub directory: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationSettings {
    pub history_limit: usize,
    pub default_seconds: u32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmartDock {
    pub height: f32,
    pub icon_size: f32,
    pub gap: f32,
    pub tray: Vec<String>,
    pub tiles: Vec<QuickAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickAction {
    DarkMode,
    Quiet,
    Sound,
    Settings,
    NightLight,
    ReduceMotion,
    Brightness,
    Wifi,
    Bluetooth,
}

impl QuickAction {
    pub(crate) const ANDROID: [Self; 7] = [
        Self::Wifi,
        Self::Bluetooth,
        Self::Sound,
        Self::DarkMode,
        Self::NightLight,
        Self::Quiet,
        Self::ReduceMotion,
    ];

    pub(crate) fn supports_compact(self) -> bool {
        matches!(
            self,
            Self::DarkMode | Self::NightLight | Self::Quiet | Self::ReduceMotion
        )
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Navigation {
    pub mode: String,
    pub visual_profile: String,
    pub tablet_maximize_apps: bool,
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub icon_size: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shade {
    pub header_button_width: f32,
    pub fullscreen: bool,
    pub wide_columns: usize,
    pub wide_threshold: f32,
    pub width: f32,
    pub height: f32,
    pub margin: f32,
    pub header_height: f32,
    pub clock_size: f32,
    pub clock_line_height: f32,
    pub brightness_y: f32,
    pub brightness_height: f32,
    pub brightness_icon_x: f32,
    pub tile_label_x: f32,
    pub tile_label_y: f32,
    pub tile_status_y: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overview {
    pub grid_threshold: f32,
    pub grid_columns: usize,
    pub grid_rows: usize,
    pub card_radius: f32,
    pub app_header_height: f32,
    pub side_scale: f32,
    pub side_offset: f32,
    pub scrim_alpha: f32,
    pub transition_stiffness: f32,
    pub transition_damping: f32,
    pub reflow_stiffness: f32,
    pub reflow_damping: f32,
    pub dismiss_stiffness: f32,
    pub dismiss_damping: f32,
    pub dismiss_threshold: f32,
    pub close_response_timeout: f32,
    pub card_width: f32,
    pub card_height: f32,
    pub gap: f32,
    pub margin: f32,
    pub header_height: f32,
    pub footer_height: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub divider_width: f32,
    pub divider_hit_width: f32,
    pub handle_width: f32,
    pub handle_height: f32,
    pub minimum_width: f32,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drag {
    pub threshold: f32,
    pub page_edge: f32,
    pub page_delay: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statusbar {
    pub font_size: f32,
    pub background_alpha: f32,
    pub height: f32,
    pub padding: f32,
    pub icon_size: f32,
    pub item_width: f32,
    pub clock_width: f32,
    pub battery_width: f32,
}
