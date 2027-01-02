//! Shell model and independently owned visual components.
use crate::{
    config::{self, AppEntry},
    desktop::{ResizeEdges, WindowMeta},
    graphics::canvas::{round_rect_path, Surface},
    graphics::text::Fonts,
    motion::Spring,
    style::TextStyle,
    theme::{ColorVariant, KeyHash, Theme, ThemeSpec, VARIANTS},
};
use smithay::{
    backend::renderer::element::memory::MemoryRenderBuffer,
    desktop::Window,
    utils::{Logical, Point, Rectangle, Size},
};
use std::collections::HashMap;
use tiny_skia::{Color, Path, PathBuilder, Transform as SkTransform};

/// Hardware backlight range. Keep a small usable floor.
pub const BRIGHTNESS_MIN: f32 = 0.02;
pub const BRIGHTNESS_MAX: f32 = 1.0;

pub struct Shell {
    pub(crate) decoration_controls: decoration_controls::DecorationControls<Window>,
    app_icons: crate::graphics::app_icons::AppIcons,
    pub apps: Vec<AppEntry>,
    overview_cards: HashMap<Window, Vec<Piece>>,
    overview_header: LayerCache,
    recent_actions: LayerCache,
    recent_backdrop: LayerCache,
    pub home: home::Home,
    pub pinned: Vec<AppEntry>,
    pins: config::Pins,
    dock_motion: dock_motion::DockMotion,
    home_taskbar: bool,
    home_active: bool,
    recents_visible: bool,
    home_visibility: Spring,
    taskbar_surface: Spring,
    /// Command that opens a terminal (the pinned one, or a fallback).
    pub terminal: Vec<String>,
    pub terminal_app: AppEntry,
    pub app_menu: Option<AppMenu>,
    exiting_app_menu: Option<AppMenu>,
    app_menu_layer: LayerCache,
    app_menu_motion: Spring,
    pub consume_menu_release: bool,
    pub launcher_open: bool,
    pub launcher_query: String,
    pub launcher_selection: Option<usize>,
    filtered: std::cell::OnceCell<std::rc::Rc<[SearchItem]>>,
    search_windows: Vec<search::SearchWindow>,
    search_scope: Scope,
    pub press_search: Option<LauncherHit>,
    hover_result: Option<usize>,
    search_rows: search_paint::SearchRows,
    search_source: Option<std::rc::Weak<[DockItem]>>,
    pub(crate) dock_items: std::cell::OnceCell<std::rc::Rc<[DockItem]>>,
    pub brightness_open: bool,
    desktop_tiles: [Option<(u64, MemoryRenderBuffer)>; 8],
    pub(crate) status_revision: u64,
    pub sound: crate::system::audio::Snapshot,
    pub player: Option<crate::system::media::Player>,
    player_layer: LayerCache,
    pub(crate) media_revision: u64,
    pub(crate) notice_drag: Option<(u32, u64, f32)>,
    notice_motion: notice_motion::NoticeMotion,
    notice_stack: notice_stack::Stack,
    notice_dots: notice_dots::Dots,
    pub system_status: crate::system::Status,
    pub notifications: crate::notifications::Snapshot,
    pub notifications_open: bool,
    banner: Option<banner::Banner>,
    statusbar_cache: LayerCache,
    navigation_handle: LayerCache,
    pub(crate) navigation_pressed: Option<SystemKey>,
    pub(crate) navigation_hover: Option<SystemKey>,
    pub shade_scroll: f32,
    shade_scroll_motion: Spring,
    shade_scroll_target: f32,
    pub dragged_identity: Option<String>,
    pub shortcut_error: Option<String>,
    pub appearance_error: Option<String>,
    drag_icon: Option<Piece>,
    split_handle: Vec<Piece>,
    pub connection_page: Option<QuickAction>,
    pub appearance_page: bool,
    style_motion: style_motion::StyleMotion,
    tile_editor: Option<Box<tile_editor::Editor>>,
    pub brightness_available: bool,
    pub brightness_error: bool,
    pub night_light_available: bool,
    pub quick_settings_open: bool,
    /// Session menu (top-bar user button) visibility.
    pub power_open: bool,
    pub(crate) power_direct: bool,
    pub(crate) power_confirm: Option<PowerAction>,
    pub(crate) power_selection: Option<usize>,
    pub night_light_on: bool,
    pub reduce_motion: bool,
    pub clock: String,
    pub calendar: calendar::Calendar,
    calendar_layer: LayerCache,
    pub(crate) spec: ThemeSpec,
    pub(crate) using_system_palette: bool,
    /// Caches for the static chrome. Rebuilding these with tiny-skia on every
    /// frame dominates the frame cost, so each buffer is keyed by its inputs and
    /// only regenerated when they change. The lists keep a couple of entries so
    /// the radial reveal can show two palettes at once.
    wallpaper: Option<WallpaperEntry>,
    previous_wallpaper: Option<WallpaperEntry>,
    wallpaper_pending: Option<std::sync::mpsc::Receiver<WallpaperEntry>>,
    wallpaper_revision: u64,
    wallpaper_fade: Spring,
    topbar_cache: Vec<Piece>,
    dock_cache: Vec<Piece>,
    decor_cache: HashMap<Window, DecorEntry>,
    /// Cached full-screen content layer of the launcher overlay, keyed by what
    /// it shows; the open/close transform is applied by the GPU.
    launcher_layer: LayerCache,
    drawer: android::Drawer,
    launcher_scrollbar: LayerCache,
    app_tiles: HashMap<String, Vec<Piece>>,
    /// Cached quick-settings sheet content (settled state only).
    qs_layer: LayerCache,
    shade_colors: shade_colors::ShadeColors,
    style_previews: Option<(u64, Surface)>,
    shade_levels: LayerCache,
    pub volume_preview: Option<u8>,
    shade_backdrop: LayerCache,
    shade_surface: LayerCache,
    notice_layer: LayerCache,
    notice_scroll: Spring,
    notice_scroll_target: f32,
    /// Cached brightness-popup content.
    brightness_layer: LayerCache,
    /// Cached session-menu content.
    power_layer: LayerCache,
    /// 1x1 scrim buffer per scheme, stretched over the output by the GPU.
    scrim_cache: Option<(u64, MemoryRenderBuffer)>,
    frame_epoch: u64,
    cursor_cache: Option<(
        bool,
        smithay::input::pointer::CursorIcon,
        MemoryRenderBuffer,
    )>,

    // ---- Motion ---------------------------------------------------------
    /// Launcher spatial progress, including a small overshoot.
    launcher: Spring,
    launcher_scroll: Spring,
    launcher_scroll_target: f32,
    /// Brightness popup spatial progress.
    brightness: Spring,
    /// Quick-settings sheet spatial progress.
    quick_settings: Spring,
    /// Session-menu spatial progress.
    power: Spring,
    power_page: Spring,
    /// Output white-balance progress in `[0, 1]`.
    night_light: Spring,
    /// M3 switch positions, indexed by quick-settings tile.
    switches: [Spring; 8],
    /// Brightness slider handle growth, `0` idle .. `1` grabbed.
    slider: Spring,
    /// Window entrance springs, `0` (hidden) .. `1` (rest).
    window_in: HashMap<Window, window_motion::Entrance>,
    window_out: HashMap<Window, window_motion::Departure>,
    window_geometry: HashMap<Window, window_motion::GeometryMotion>,
    launch_origins: window_motion::LaunchOrigins,
    starting: Option<window_motion::StartingSurface>,
    /// Per-control press/ripple animation state.
    press: HashMap<PressKey, PressAnim>,
    /// Hovered chrome element, for M3 state layers.
    hover_top: Option<TopAction>,
    hover_dock: Option<usize>,
    hover_power: Option<usize>,
    pub press_top: Option<TopAction>,
    pub press_dock: Option<usize>,
    pub press_tile: Option<QuickAction>,
    pub(crate) hover_tile: Option<ShadeTile>,
    pub(crate) focus_tile: Option<ShadeTile>,
    pub press_chip: Option<usize>,
    pub(crate) press_style: Option<StyleHit>,
    pub press_launch: Option<usize>,
    /// Session-menu row under a swallowed press.
    pub press_power: Option<usize>,
    /// Screen rect the launcher grows out of (dock launcher or top-bar button).
    pub launcher_origin: Option<RectF>,
    /// Screen rect the quick-settings sheet grows out of.
    qs_origin: Option<RectF>,
    style_images: personalize::StyleImages,
    swatches: [Option<(u32, personalize::Swatches)>; 2],
}

mod android;
use android::text as ui;
pub(crate) use android::{drawer_buttons, russian};
mod app_identity;
mod app_menu;
mod switcher;
pub(crate) use switcher::{SwitchItem, SwitchLayout};
mod brightness;
mod catalog;
mod cursor;
mod decoration;
mod decoration_controls;
pub use decoration_controls::DecorButton;
mod decoration_frame;
mod dock;
mod floating_dock;
pub use floating_dock::floating_dock_padding;
mod dock_motion;
mod feedback;
mod launcher;
mod search;
pub use search::{Scope, SearchItem};
mod launcher_scroll;
mod layout;
mod model;
mod pinning;
mod search_paint;
pub use app_menu::AppMenu;
pub(crate) use app_menu::{MenuTarget, WALLPAPERS};
mod connections;
mod motion;
mod paint;
mod power;
pub(crate) use power::{POWER_BACK, POWER_CANCEL, POWER_CONFIRM, POWER_SETTINGS};
mod quick_settings;
mod shade_colors;
mod shade_frame;
mod style_motion;
pub(crate) use style_motion::ShadeTile;
mod tile_editor;
pub(crate) use tile_editor::edit_tiles_button;
mod topbar;
mod wallpaper;
mod window_motion;
pub use layout::*;
use paint::*;
pub use window_motion::WindowPose;
#[cfg(test)]
mod tests;

mod types;
pub use types::*;

mod app_grid;
mod buttons;
mod launcher_tile;
mod material;
mod placement;
pub use placement::shade_contour;
mod shade_reveal;

mod calendar;
pub use calendar::{calendar_hit, calendar_rect, CalendarAction};

mod focus;
pub use focus::{FocusAction, FocusTimer};
mod home;
pub use home::{home_layout, HomeHit};

pub(crate) mod android_shade;
mod personalize;
pub use personalize::StyleChoice;
pub(crate) use personalize::StyleHit;
mod shade_controls;
pub(crate) use android_shade::shade_focus;
pub use android_shade::{shade_brightness_hit, shade_brightness_value, shade_page_button};
pub use shade_controls::{shade_header_button, shade_volume_hit, shade_volume_value, LevelHit};
mod navigation;
pub use navigation::*;
mod system_bar;
pub use system_bar::*;

mod overview;
pub use overview::recent_action_rects;
mod recent_strip;
pub(crate) use recent_strip::{RecentInfo, TaskBadge};

mod shortcut_drag;

#[cfg(test)]
mod previews;

mod statusbar;
pub use statusbar::*;
mod banner;
mod media;
mod notice_dots;
mod notice_motion;
mod notice_stack;
mod notifications;
pub use notifications::NotificationHit;
