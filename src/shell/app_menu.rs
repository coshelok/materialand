//! Shared dock/home shortcut actions for launcher, dock and home tiles.
use super::*;
#[derive(Clone)]
pub struct AppMenu {
    pub app: AppEntry,
    pub point: Point<f64, Logical>,
    pub error: bool,
    pub pressed: Option<usize>,
    pub selected: usize,
    pub windows: Vec<(Window, String)>,
    first: usize,
    scroll: f64,
}

pub struct MenuLayout {
    pub rect: RectF,
    pub rows: std::ops::Range<usize>,
    stride: f32,
}

impl MenuLayout {
    pub fn button(&self, index: usize) -> RectF {
        let d = &config::design().app_menu;
        RectF {
            x: self.rect.x + d.row_inset,
            y: self.rect.y + d.row_y + (index - self.rows.start) as f32 * self.stride,
            w: (self.rect.w - 2. * d.row_inset).max(1.),
            h: d.row_height,
        }
    }

    pub fn hit(&self, point: Point<f64, Logical>) -> Option<usize> {
        if !self.rect.contains(point) {
            return None;
        }
        self.rows.clone().find(|&i| self.button(i).contains(point))
    }
}

impl AppMenu {
    pub fn len(&self) -> usize {
        2 + self.app.actions.len() + self.windows.len()
    }
    pub fn layout(&self, w: f32, h: f32) -> MenuLayout {
        let d = &config::design().app_menu;
        let width = d.width.min((w - 2. * d.margin).max(1.));
        let stride = (d.home_row_y - d.row_y).max(d.row_height).max(1.);
        let available = (h - 2. * d.margin).max(1.);
        let base = d.height.max(d.row_y + stride + d.row_height);
        let one = base - stride;
        let capacity = 1 + ((available - one).max(0.) / stride).floor() as usize;
        let count = self.len().min(capacity);
        let height = (one + (count - 1) as f32 * stride).min(available);
        // Resizing an open menu must not leave the keyboard selection offscreen.
        let first = self.first.clamp(
            (self.selected + 1).saturating_sub(count),
            self.selected.min(self.len() - count),
        );
        let rect = RectF {
            x: (self.point.x as f32 - width / 2.)
                .clamp(d.margin, (w - width - d.margin).max(d.margin)),
            y: (self.point.y as f32 - height - d.margin)
                .clamp(d.margin, (h - height - d.margin).max(d.margin)),
            w: width,
            h: height,
        };
        MenuLayout {
            rect,
            rows: first..first + count,
            stride,
        }
    }
    pub fn navigate(&mut self, step: isize, w: f32, h: f32) {
        let visible = self.layout(w, h).rows;
        self.selected = self
            .selected
            .saturating_add_signed(step)
            .min(self.len() - 1);
        self.first = visible.start.clamp(
            (self.selected + 1).saturating_sub(visible.len()),
            self.selected,
        );
        self.pressed = None;
    }
    pub fn scroll(&mut self, delta: f64, w: f32, h: f32) {
        if !delta.is_finite() {
            return;
        }
        let visible = self.layout(w, h).rows;
        self.scroll += delta / 84.;
        let step = self.scroll.trunc() as isize;
        if step == 0 {
            return;
        }
        self.scroll -= step as f64;
        self.first = visible
            .start
            .saturating_add_signed(step)
            .min(self.len() - visible.len());
        self.selected = self
            .selected
            .clamp(self.first, self.first + visible.len() - 1);
        self.pressed = None;
    }
}

impl Shell {
    pub fn open_app_menu(
        &mut self,
        app: AppEntry,
        point: Point<f64, Logical>,
        windows: Vec<(Window, String)>,
    ) {
        self.cancel_presses();
        self.consume_menu_release = false;
        self.app_menu = Some(AppMenu {
            app,
            point,
            error: false,
            pressed: None,
            windows,
            first: 0,
            scroll: 0.,
            selected: 0,
        });
    }
    pub fn close_app_menu(&mut self) {
        self.app_menu = None;
        self.consume_menu_release = false;
    }
    pub fn activate_pin_menu(&mut self) {
        let Some(menu) = &self.app_menu else {
            return;
        };
        let app = menu.app.clone();
        match self.toggle_pin(app) {
            Ok(()) => self.close_app_menu(),
            Err(error) => {
                tracing::warn!(%error, "could not save dock pins");
                if let Some(menu) = &mut self.app_menu {
                    menu.error = true;
                }
            }
        }
    }
    pub fn activate_home_menu(&mut self) {
        let Some(menu) = &self.app_menu else {
            return;
        };
        let app = menu.app.clone();
        match self.toggle_home_app(app) {
            Ok(()) => self.close_app_menu(),
            Err(error) => {
                tracing::warn!(%error, "could not save home shortcuts");
                if let Some(menu) = &mut self.app_menu {
                    menu.error = true;
                }
            }
        }
    }
    pub fn render_app_menu(
        &self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        mask: Option<CircleMask>,
    ) -> Option<(MemoryRenderBuffer, Point<f64, Logical>)> {
        let design = crate::config::design();
        let menu = self.app_menu.as_ref()?;
        let layout = menu.layout(w, h);
        let rect = layout.rect;
        let mut surface = Surface::new(
            (rect.w + 2.0 * design.shadow.padding).ceil() as u32,
            (rect.h + 2.0 * design.shadow.padding).ceil() as u32,
        );
        surface.shadow_round_rect(
            design.shadow.padding,
            design.shadow.padding,
            rect.w,
            rect.h,
            material::CARD_RADIUS,
            design.shadow.spread,
            theme.shadow,
        );
        surface.fill_round_rect(
            design.shadow.padding,
            design.shadow.padding,
            rect.w,
            rect.h,
            material::CARD_RADIUS,
            theme.surface_container_low,
        );
        let page = if layout.rows.len() < menu.len() {
            format!(
                "{}–{} / {}",
                layout.rows.start + 1,
                layout.rows.end,
                menu.len()
            )
        } else {
            String::new()
        };
        let page_width = if page.is_empty() { 0. } else { 96. };
        let logo = if android_mode() && rect.w > 270. {
            self.adaptive_icon(
                &mut surface,
                fonts,
                theme,
                &menu.app.icon,
                (design.shadow.padding + 34., design.shadow.padding + 28.),
                36.,
            );
            42.
        } else {
            0.
        };
        let title = fit_text(
            fonts,
            material::title(),
            if menu.error {
                ui("Could not save changes", "Не удалось сохранить")
            } else {
                &menu.app.name
            },
            (rect.w - 2.0 * design.app_menu.title_x - page_width - logo).max(1.),
        );
        fonts.draw_text_role(
            &mut surface,
            design.shadow.padding + design.app_menu.title_x + logo,
            design.shadow.padding + design.app_menu.title_y,
            material::title(),
            &title,
            theme.on_surface_variant,
        );
        if !page.is_empty() {
            fonts.draw_text_role(
                &mut surface,
                design.shadow.padding + rect.w - design.app_menu.title_x - page_width,
                design.shadow.padding + design.app_menu.title_y + 4.,
                material::label(),
                &page,
                theme.on_surface_variant,
            );
        }
        for row in layout.rows.clone() {
            let button = layout.button(row);
            let y = button.y - rect.y + design.shadow.padding;
            surface.fill_round_rect(
                design.shadow.padding + design.app_menu.row_inset,
                y,
                button.w,
                button.h,
                material::CARD_RADIUS / 2.0,
                if menu.selected == row {
                    theme.secondary_container
                } else {
                    theme.surface_container
                },
            );
            let (icon, label) = match row {
                0 if self.is_pinned(&menu.app) => (
                    "remove",
                    if tablet_mode() || smart_dock() {
                        ui("Unpin from taskbar", "Открепить от панели")
                    } else {
                        "Unpin from dock"
                    },
                ),
                0 => (
                    "add",
                    if tablet_mode() || smart_dock() {
                        ui("Pin to taskbar", "Закрепить на панели")
                    } else {
                        "Pin to dock"
                    },
                ),
                1 if self.is_on_home(&menu.app) => {
                    ("home", ui("Remove from home", "Убрать с главного экрана"))
                }
                1 => ("home", ui("Add to home screen", "На главный экран")),
                n => {
                    if let Some(action) = menu.app.actions.get(n - 2) {
                        ("launch", action.name.as_str())
                    } else {
                        let title = &menu.windows[n - 2 - menu.app.actions.len()].1;
                        (
                            "web_asset",
                            if title.is_empty() {
                                ui("Untitled window", "Окно без названия")
                            } else {
                                title.as_str()
                            },
                        )
                    }
                }
            };
            let on = if menu.selected == row {
                theme.on_secondary_container
            } else {
                theme.on_surface
            };
            fonts.draw_icon_centered(
                &mut surface,
                design.shadow.padding + design.app_menu.icon_x,
                y + button.h / 2.0,
                icon,
                design.app_menu.icon_size,
                on,
            );
            let width = rect.w - design.app_menu.label_x - design.app_menu.row_inset - 12.;
            let label = fit_text(fonts, material::body(), label, width.max(1.));
            fonts.draw_text_role(
                &mut surface,
                design.shadow.padding + design.app_menu.label_x,
                y + design.app_menu.label_y,
                material::body(),
                &label,
                on,
            );
        }
        let buffer = surface.to_memory_buffer();
        Some(masked_from(
            &surface,
            mask,
            &buffer,
            (
                f64::from(rect.x - design.shadow.padding),
                f64::from(rect.y - design.shadow.padding),
            )
                .into(),
        ))
    }
}
