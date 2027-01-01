//! Shared dock/home shortcut actions for launcher, dock and home tiles.
use super::placement::CardPlacement;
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
        // Reopening the same shortcut reverses its flight without a jump.
        // Another shortcut owns new content and starts a fresh entrance.
        let resume = self
            .exiting_app_menu
            .as_ref()
            .is_some_and(|menu| menu.app == app && menu.point == point && menu.windows == windows);
        self.exiting_app_menu = None;
        if !resume {
            self.app_menu_layer.clear();
            self.app_menu_motion
                .snap(if self.reduce_motion || !android_mode() {
                    1.
                } else {
                    0.
                });
        }
        self.app_menu_motion.set_target(1.);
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
        if let Some(menu) = self.app_menu.take() {
            if !self.reduce_motion
                && android_mode()
                && self.app_menu_layer.as_ref().is_some()
                && self.app_menu_motion.value() > 0.
            {
                self.exiting_app_menu = Some(menu);
                self.app_menu_motion.set_target(0.);
            } else {
                self.finish_app_menu_motion();
            }
        }
        self.consume_menu_release = false;
    }

    pub(super) fn finish_app_menu_motion(&mut self) {
        self.exiting_app_menu = None;
        self.app_menu_motion
            .snap(if self.app_menu.is_some() { 1. } else { 0. });
        if self.app_menu.is_none() {
            self.app_menu_layer.clear();
        }
    }

    pub(super) fn tick_app_menu(&mut self, dt: f32) -> bool {
        let active = self.app_menu_motion.step_panel(dt);
        if !active && self.exiting_app_menu.is_some() {
            self.finish_app_menu_motion();
            return true;
        }
        active
    }

    fn menu_placement(&self, menu: &AppMenu, w: f32, h: f32) -> CardPlacement {
        let source = menu.layout(w, h).rect;
        let progress = self.app_menu_motion.value().clamp(0., 1.);
        let scale = 0.88 + 0.12 * progress;
        let anchor = (menu.point.x as f32).clamp(source.x, source.right());
        CardPlacement {
            source,
            target: RectF {
                x: anchor + (source.x - anchor) * scale,
                y: source.bottom() - source.h * scale,
                w: source.w * scale,
                h: source.h * scale,
            },
        }
    }

    pub(crate) fn app_menu_point(
        &self,
        w: f32,
        h: f32,
        point: Point<f64, Logical>,
    ) -> Point<f64, Logical> {
        self.app_menu
            .as_ref()
            .map_or(point, |menu| self.menu_placement(menu, w, h).unmap(point))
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
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
    ) -> Option<OverlayFrame> {
        let menu = self.app_menu.as_ref().or(self.exiting_app_menu.as_ref())?;
        let layout = menu.layout(w, h);
        let placement = self.menu_placement(menu, w, h);
        let pad = config::design().shadow.padding;
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .f32(layout.rect.w)
            .f32(layout.rect.h)
            .u64(layout.rows.start as u64)
            .u64(layout.rows.end as u64)
            .u64(menu.selected as u64)
            .bool(menu.error)
            .bool(self.is_pinned(&menu.app))
            .bool(self.is_on_home(&menu.app))
            .finish();
        // Closing uses the last visible raster, even if an action changed
        // pin state or the catalog in the meantime.
        if self.app_menu.is_some() && !self.app_menu_layer.select(key) {
            let surface = self.paint_app_menu(theme, fonts, menu, &layout);
            let buffer = surface.to_memory_buffer();
            self.app_menu_layer.store(CachedLayer {
                key,
                surface,
                buffer,
            });
        }
        let layer = self.app_menu_layer.as_ref()?;
        let scale = placement.target.w / placement.source.w;
        let loc = (
            f64::from(placement.target.x - pad * scale),
            f64::from(placement.target.y - pad * scale),
        )
            .into();
        let size = Some(
            (
                (layer.surface.width() as f32 * scale).round().max(1.) as i32,
                (layer.surface.pixmap.height() as f32 * scale)
                    .round()
                    .max(1.) as i32,
            )
                .into(),
        );
        let alpha = crate::motion::smooth_opacity(self.app_menu_motion.value());
        Some(OverlayFrame::single(layer.buffer.clone(), loc, size, alpha))
    }

    fn paint_app_menu(
        &self,
        theme: &Theme,
        fonts: &mut Fonts,
        menu: &AppMenu,
        layout: &MenuLayout,
    ) -> Surface {
        let design = config::design();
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
        surface
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_app_menu_motion_reuses_raster_and_tracks_input() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        let theme = spec.dark();
        let app = shell.terminal_app.clone();
        let anchor = (1860., 1000.).into();
        shell.open_app_menu(app.clone(), anchor, vec![]);
        let draw = |shell: &mut Shell, fonts: &mut Fonts| {
            shell.render_app_menu(&theme, fonts, w, h).unwrap()
        };
        let start = draw(&mut shell, &mut fonts);
        assert_eq!(start.pieces[0].1, 0.);
        let raster = shell
            .app_menu_layer
            .as_ref()
            .unwrap()
            .surface
            .pixmap
            .data()
            .as_ptr();
        shell.tick(0.06);
        let mid = draw(&mut shell, &mut fonts);
        assert!(mid.pieces[0].1 > 0. && mid.pieces[0].1 < 1.);
        assert!(mid.pieces[0].0.size.unwrap().w > start.pieces[0].0.size.unwrap().w);
        let menu = shell.app_menu.as_ref().unwrap();
        let row = shell
            .menu_placement(menu, w, h)
            .map_rect(menu.layout(w, h).button(0));
        let p = (f64::from(row.x + row.w / 2.), f64::from(row.y + row.h / 2.)).into();
        assert_eq!(
            menu.layout(w, h).hit(shell.app_menu_point(w, h, p)),
            Some(0)
        );
        shell.tick(1.);
        let rest = draw(&mut shell, &mut fonts);
        assert_eq!(rest.pieces[0].1, 1.);
        assert_eq!(
            shell
                .app_menu_layer
                .as_ref()
                .unwrap()
                .surface
                .pixmap
                .data()
                .as_ptr(),
            raster
        );
        shell.close_app_menu();
        assert!(shell.app_menu.is_none());
        assert_eq!(draw(&mut shell, &mut fonts).pieces[0].1, 1.);
        shell.tick(0.06);
        let closing = draw(&mut shell, &mut fonts);
        assert!(closing.pieces[0].1 < 1.);
        shell.open_app_menu(app.clone(), anchor, vec![]);
        let reversed = draw(&mut shell, &mut fonts);
        assert_eq!(closing.pieces[0].0.loc, reversed.pieces[0].0.loc);
        assert_eq!(closing.pieces[0].0.size, reversed.pieces[0].0.size);
        assert_eq!(closing.pieces[0].1, reversed.pieces[0].1);
        assert_eq!(
            shell
                .app_menu_layer
                .as_ref()
                .unwrap()
                .surface
                .pixmap
                .data()
                .as_ptr(),
            raster
        );
        shell.close_app_menu();
        shell.tick(1.);
        assert!(shell.render_app_menu(&theme, &mut fonts, w, h).is_none());
        shell.open_app_menu(app.clone(), anchor, vec![]);
        shell.set_reduce_motion(true);
        assert_eq!(draw(&mut shell, &mut fonts).pieces[0].1, 1.);
        shell.close_app_menu();
        assert!(shell.render_app_menu(&theme, &mut fonts, w, h).is_none());
        shell.set_reduce_motion(false);
        shell.open_app_menu(app.clone(), anchor, vec![]);
        shell.tick(0.06);
        draw(&mut shell, &mut fonts);
        shell.close_app_menu();
        shell.open_app_menu(app, (120., 120.).into(), vec![]);
        assert!(shell.exiting_app_menu.is_none());
        assert_eq!(draw(&mut shell, &mut fonts).pieces[0].1, 0.);
    }
}
