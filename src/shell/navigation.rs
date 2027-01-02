//! Mouse/keyboard access remains available alongside laptop touchpad gestures.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    Home,
    Launcher,
    Overview,
    Shade,
}
pub fn tablet_mode() -> bool {
    matches!(
        config::design().navigation.mode.as_str(),
        "android" | "tablet"
    )
}
pub fn android_mode() -> bool {
    config::design().navigation.mode == "android"
}
pub fn smart_dock() -> bool {
    config::design().navigation.mode == "smart_dock"
}
pub fn tray_width(w: f32) -> f32 {
    let design = config::design();
    let status = &design.statusbar;
    let items = &design.smart_dock.tray;
    if items.is_empty() {
        return 0.0;
    }
    let natural = items
        .iter()
        .map(|name| match name.as_str() {
            "clock" => status.clock_width,
            "battery" => status.battery_width,
            _ => status.item_width,
        })
        .sum::<f32>();
    (w * 0.48).min(natural + 2.0 * status.padding)
}
pub fn top_inset() -> f32 {
    if smart_dock() {
        return 0.0;
    }
    if tablet_mode() {
        config::design().statusbar.height
    } else {
        let d = config::design();
        d.topbar.height + 2.0 * d.topbar.margin
    }
}
pub fn bottom_inset() -> f32 {
    let d = config::design();
    d.dock.height + d.dock.margin
}

pub fn navigation_handle_hit(w: f32, h: f32) -> RectF {
    RectF {
        x: (w - 192.0) / 2.0,
        y: h - 28.0,
        w: 192.0,
        h: 28.0,
    }
}

/// Wide Home places search and the taskbar in a single bottom shelf.
pub fn tablet_home_shelf(w: f32, h: f32) -> bool {
    let d = config::design();
    if !d.home.show_search || (w - 2. * d.home.margin_x).min(d.home.max_width) < 640. {
        return false;
    }
    if android_mode() {
        w >= 1080. && h >= 600.
    } else {
        tablet_mode() && w >= 900. && h >= 650.
    }
}
pub(super) fn home_shelf_metrics(w: f32) -> (f32, f32, f32) {
    let d = config::design();
    let width = (w - 2.0 * d.home.margin_x).min(d.home.max_width);
    if android_mode() {
        // Leave room for six full-size targets, including the taskbar margins.
        let width = width.min(1120.);
        let search = (width - 598.).clamp(310., 504.).min(d.home.search_width);
        return ((w - width) / 2., search, width - search - 24.);
    }
    let search = (width * 0.37).clamp(220.0, 640.0).min(d.home.search_width);
    ((w - width) / 2.0, search, (width - search - 24.0).max(1.0))
}
// Invisible launch-animation origin retained for desktop-mode compatibility.
pub fn navigation_rect(w: f32, h: f32) -> RectF {
    let d = &config::design().navigation;
    let width = d.width.min((w - 2.0 * d.margin).max(1.0));
    RectF {
        x: (w - width) / 2.0,
        y: (h - d.height - d.margin).max(0.0),
        w: width,
        h: d.height,
    }
}
impl Shell {
    pub fn sync_home_context(&mut self, w: f32, h: f32, home: bool, overview: bool) -> bool {
        // Move the shelf down to the app row as soon as the icon unfolds.
        // Otherwise the work area cuts the Home search field in half.
        let home = home && !self.starting_app();
        let active = home && !overview;
        let shelf = active && tablet_home_shelf(w, h);
        let changed = self.home_taskbar != shelf
            || self.home_active != active
            || self.recents_visible != overview;
        if self.home_active != active {
            // The navigation row changes its anchor. A stationary pointer
            // over the old key must not highlight a key across the screen.
            self.navigation_hover = None;
        }
        self.recents_visible = overview;
        self.home_taskbar = shelf;
        self.home_active = active;
        let raised = shelf || (active && super::system_bar::inline_capable(w));
        self.taskbar_surface
            .set_target(if raised { 0.0 } else { 1.0 });
        self.home_visibility
            .set_target(if home || !tablet_mode() { 1.0 } else { 0.0 });
        if self.reduce_motion {
            self.home_visibility.finish();
            self.taskbar_surface.finish();
        }
        changed
    }
    pub(super) fn taskbar_space(&self, w: f32) -> (f32, f32) {
        if smart_dock() {
            let width = (w - tray_width(w)).max(1.0);
            return (width / 2.0, width);
        }
        if self.inline_navigation(w) {
            return (w / 2., (w - 2. * SYSTEM_SIDE).max(1.));
        }
        if self.home_taskbar {
            let (left, search, available) = home_shelf_metrics(w);
            (left + search + 24.0 + available / 2.0, available)
        } else {
            (w / 2.0, w)
        }
    }
    /// The taskbar follows drawer/shade expansion off the bottom edge.
    pub fn taskbar_offset(&self) -> f32 {
        if !tablet_mode() {
            return 0.0;
        }
        let expansion = self.launcher_progress().max(self.quick_settings_progress());
        crate::motion::smooth_opacity(expansion) * (bottom_inset() + floating_dock_padding())
    }
    pub fn taskbar_interactive(&self) -> bool {
        !tablet_mode()
            || (self.launcher_progress() <= 0.001 && self.quick_settings_progress() <= 0.001)
    }

    pub fn render_split_handle(&mut self, theme: &Theme) -> MemoryRenderBuffer {
        let d = &config::design().split;
        let key = theme.cache_key();
        if let Some(piece) = self.split_handle.iter().find(|p| p.key == key) {
            return piece.buffer.clone();
        }
        let mut surface = Surface::new(d.handle_width.ceil() as u32, d.handle_height.ceil() as u32);
        surface.fill_round_rect(
            0.0,
            0.0,
            d.handle_width,
            d.handle_height,
            d.handle_width / 2.0,
            theme.primary,
        );
        let buffer = surface.to_memory_buffer();
        self.split_handle.push(Piece {
            key,
            surface,
            buffer: buffer.clone(),
        });
        if self.split_handle.len() > 2 {
            self.split_handle.remove(0);
        }
        buffer
    }
}
