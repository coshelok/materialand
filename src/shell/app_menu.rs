//! Shared dock/home shortcut actions for launcher, dock and home tiles.
use super::placement::CardPlacement;
use super::*;
mod picker;
pub(crate) use picker::WALLPAPERS;

fn action_icon(label: &str) -> &'static str {
    if !android_mode() {
        return "launch";
    }
    let name = label.to_lowercase();
    if ["private", "incognito", "приват", "инкогнито"]
        .iter()
        .any(|s| name.contains(s))
    {
        "visibility_off"
    } else if name.contains("profil") || name.contains("профил") {
        "account_circle"
    } else if name.contains("new window") || name.contains("новое окно") {
        "new_window"
    } else if name.contains("new tab") || name.contains("вкладк") {
        "tab_new_right"
    } else if matches!(name.as_str(), "sound" | "звук") {
        "volume_up"
    } else {
        "launch"
    }
}
/// Window titles and app IDs never become executable commands. Bind a
/// task menu to the actual live window, even if its slot changes.
#[derive(Clone, PartialEq)]
pub(crate) enum MenuTarget {
    Home,
    Shortcut {
        app: AppEntry,
        windows: Vec<(Window, String)>,
    },
    Task {
        window: Window,
        icon: String,
        title: String,
    },
}

#[derive(Clone)]
pub struct AppMenu {
    pub(crate) target: MenuTarget,
    pub point: Point<f64, Logical>,
    pub error: bool,
    pub pressed: Option<usize>,
    pub selected: usize,
    pub(crate) highlight: bool,
    picker: Option<picker::Picker>,
    first: usize,
    scroll: f64,
}

pub struct MenuLayout {
    pub rect: RectF,
    pub rows: std::ops::Range<usize>,
    stride: f32,
    group_gap: f32,
    previews: Option<[RectF; 3]>,
}

impl MenuLayout {
    pub fn button(&self, index: usize) -> RectF {
        let d = &config::design().app_menu;
        RectF {
            x: self.rect.x + d.row_inset,
            y: self.rect.y
                + self.previews.map_or(d.row_y, |_| picker::HEADER)
                + (index - self.rows.start) as f32 * self.stride
                + if index >= 2 && self.rows.start < 2 {
                    self.group_gap
                } else {
                    0.
                },
            w: (self.rect.w - 2. * d.row_inset).max(1.),
            h: d.row_height,
        }
    }

    pub fn hit(&self, point: Point<f64, Logical>) -> Option<usize> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(index) = self
            .previews
            .as_ref()
            .and_then(|rects| rects.iter().position(|r| r.contains_rounded(point, 18.)))
        {
            return Some(picker::FIRST + index);
        }
        self.rows.clone().find(|&i| self.button(i).contains(point))
    }
}

impl AppMenu {
    pub fn len(&self) -> usize {
        match &self.target {
            MenuTarget::Shortcut { app, windows } => 2 + app.actions.len() + windows.len(),
            MenuTarget::Task { .. } | MenuTarget::Home => 3,
        }
    }

    pub(crate) fn shortcut(&self) -> Option<&AppEntry> {
        match &self.target {
            MenuTarget::Shortcut { app, .. } => Some(app),
            _ => None,
        }
    }

    pub fn layout(&self, w: f32, h: f32) -> MenuLayout {
        let d = &config::design().app_menu;
        let width = d.width.min((w - 2. * d.margin).max(1.));
        let stride = (d.home_row_y - d.row_y).max(d.row_height).max(1.);
        let base = d.height.max(d.row_y + stride + d.row_height);
        let one = base - stride;
        let android = android_mode();
        let (top, bottom) = if android && h > one + 2. * d.margin + top_inset() + 56. {
            (
                d.margin + top_inset(),
                h - d.margin - if button_navigation() { 56. } else { 28. },
            )
        } else {
            (d.margin, h - d.margin)
        };
        let available = (bottom - top).max(1.);
        let home = self.target == MenuTarget::Home;
        let previews = home && width >= 240. && available >= picker::HEADER + 3. * stride + 16.;
        let one = if previews {
            picker::HEADER + stride + 14.
        } else {
            one
        };
        let group_gap = if android && !home && self.len() > 2 {
            8.
        } else {
            0.
        };
        let capacity = 1 + ((available - one - group_gap).max(0.) / stride).floor() as usize;
        let count = self.len().min(capacity);
        let height = (one + (count - 1) as f32 * stride + group_gap).min(available);
        // Resizing an open menu must not leave the keyboard selection offscreen.
        let selected = self.selected.min(self.len() - 1);
        let first = self.first.clamp(
            (selected + 1).saturating_sub(count),
            selected.min(self.len() - count),
        );
        let (cx, cy) = (self.point.x as f32, self.point.y as f32);
        let mut x = cx - width / 2.;
        let mut y = cy - height - d.margin;
        if home {
            y = if cy - height - 12. >= top {
                cy - height - 12.
            } else {
                cy + 12.
            };
        } else if matches!(self.target, MenuTarget::Task { .. }) {
            x = cx - 42.;
            // The heading takes the place of the task pill. Keep the
            // entire menu in the workspace even on the last row.
            y = cy - 25.;
        } else if android {
            // Leave the source icon visible, including its label below.
            let above = cy - height - 46.;
            let below = cy + 74.;
            y = if above >= top {
                above
            } else if below + height <= bottom {
                below
            } else {
                // A tall list still fits beside the shortcut on a large display.
                if cx + 48. + width < w - d.margin {
                    x = cx + 48.;
                } else if cx - 48. - width >= d.margin {
                    x = cx - 48. - width;
                }
                cy - height / 2.
            };
        }
        let rect = RectF {
            x: x.clamp(d.margin, (w - width - d.margin).max(d.margin)),
            y: y.clamp(top, (bottom - height).max(top)),
            w: width,
            h: height,
        };
        MenuLayout {
            rect,
            rows: first..first + count,
            stride,
            group_gap,
            previews: self
                .picker
                .as_ref()
                .filter(|_| previews)
                .map(|p| p.slots(rect)),
        }
    }
    pub fn navigate(&mut self, step: isize, w: f32, h: f32) {
        self.highlight = true;
        let layout = self.layout(w, h);
        let visible = layout.rows;
        if self.selected >= picker::FIRST {
            self.selected = 0;
            self.pressed = None;
            if step == 1 {
                return;
            }
        }
        if step == -1 && self.selected == 0 && layout.previews.is_some() {
            self.selected = picker::FIRST + picker::active_index().unwrap_or(0);
            self.pressed = None;
            return;
        }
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
    pub(crate) fn open_home_menu(&mut self, point: Point<f64, Logical>) {
        self.open_menu(MenuTarget::Home, point);
    }

    pub(crate) fn home_menu_open(&self) -> bool {
        self.app_menu
            .as_ref()
            .is_some_and(|m| m.target == MenuTarget::Home)
    }

    pub fn open_app_menu(
        &mut self,
        app: AppEntry,
        point: Point<f64, Logical>,
        windows: Vec<(Window, String)>,
    ) {
        self.open_menu(MenuTarget::Shortcut { app, windows }, point);
    }

    pub(crate) fn open_task_menu(&mut self, window: Window, meta: &WindowMeta, badge: RectF) {
        let title = if meta.title.trim().is_empty() {
            &meta.app_id
        } else {
            &meta.title
        };
        let icon = self.window_icon(meta).key.to_owned();
        let point = (f64::from(badge.x + 42.), f64::from(badge.y + badge.h / 2.)).into();
        self.open_menu(
            MenuTarget::Task {
                window,
                icon,
                title: title.clone(),
            },
            point,
        );
    }

    fn open_menu(&mut self, target: MenuTarget, point: Point<f64, Logical>) {
        self.cancel_presses();
        self.consume_menu_release = false;
        // Reopening the same shortcut reverses its flight without a jump.
        // Another shortcut owns new content and starts a fresh entrance.
        let resume = self
            .exiting_app_menu
            .as_ref()
            .is_some_and(|menu| menu.target == target && menu.point == point);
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
            picker: (target == MenuTarget::Home).then(picker::Picker::new),
            target,
            point,
            error: false,
            pressed: None,
            first: 0,
            scroll: 0.,
            selected: 0,
            highlight: !android_mode(),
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
        let mut active = self.app_menu_motion.step_panel(dt);
        if let Some(picker) = self.app_menu.as_mut().and_then(|m| m.picker.as_mut()) {
            active |= picker.tick(dt, self.reduce_motion);
        }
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
        let anchor_y = (menu.point.y as f32).clamp(source.y, source.bottom());
        CardPlacement {
            source,
            target: RectF {
                x: anchor + (source.x - anchor) * scale,
                y: anchor_y + (source.y - anchor_y) * scale,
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
        let Some(app) = self.app_menu.as_ref().and_then(AppMenu::shortcut).cloned() else {
            return;
        };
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
        let Some(app) = self.app_menu.as_ref().and_then(AppMenu::shortcut).cloned() else {
            return;
        };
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
            .bool(menu.highlight)
            .u64(menu.pressed.unwrap_or(usize::MAX) as u64)
            .bool(menu.error)
            .bool(menu.shortcut().is_some_and(|app| self.is_pinned(app)))
            .bool(menu.shortcut().is_some_and(|app| self.is_on_home(app)))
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
        let mut frame = OverlayFrame::single(layer.buffer.clone(), loc, size, alpha);
        if let (Some(rects), Some(picker)) = (layout.previews, &menu.picker) {
            if let Some(samples) = self.style_images.quick_previews(fonts) {
                picker.append(&mut frame, placement, rects, menu, samples, alpha);
            }
        }
        Some(frame)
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
        let (icon, name): (&str, &str) = match &menu.target {
            MenuTarget::Home => ("", ui("Home screen", "Главный экран")),
            MenuTarget::Shortcut { app, .. } => (&app.icon, &app.name),
            MenuTarget::Task { icon, title, .. } => (icon, title),
        };
        let logo = if !icon.is_empty() && android_mode() && rect.w > 270. {
            self.adaptive_icon(
                &mut surface,
                fonts,
                theme,
                icon,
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
                name
            },
            (rect.w - 2.0 * design.app_menu.title_x - page_width - logo).max(1.),
        );
        fonts.draw_text_role(
            &mut surface,
            design.shadow.padding + design.app_menu.title_x + logo,
            design.shadow.padding + design.app_menu.title_y,
            material::title(),
            if layout.previews.is_none() {
                &title
            } else {
                ""
            },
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
            let selected = menu.highlight && menu.selected == row;
            let pressed = menu.pressed == Some(row) && selected;
            let radius = |end: bool| {
                if !android_mode() {
                    material::CARD_RADIUS / 2.
                } else if pressed {
                    12.
                } else if end {
                    21.
                } else {
                    5.
                }
            };
            let path = crate::graphics::canvas::row_path(
                design.shadow.padding + design.app_menu.row_inset,
                y,
                button.w,
                button.h,
                radius(row == layout.rows.start || row == 2 && layout.group_gap > 0.),
                radius(row + 1 == layout.rows.end || row == 1 && layout.group_gap > 0.),
            );
            let (fill, on) = if pressed {
                (theme.primary_container, theme.on_primary_container)
            } else if selected {
                (theme.secondary_container, theme.on_secondary_container)
            } else {
                (theme.surface_container, theme.on_surface)
            };
            surface.fill_path(&path, fill);
            let (icon, label) = match &menu.target {
                MenuTarget::Home => match row {
                    0 => ("palette", ui("Wallpaper & style", "Обои и стиль")),
                    1 => ("widgets", ui("Widgets", "Виджеты")),
                    _ => ("settings", ui("Home settings", "Настройки главного экрана")),
                },
                MenuTarget::Task { .. } => match row {
                    0 => ("open_in_full", ui("Open", "Открыть")),
                    1 => ("splitscreen", ui("Split screen", "Разделить экран")),
                    _ => ("close", ui("Close", "Закрыть")),
                },
                MenuTarget::Shortcut { app, windows } => match row {
                    0 if self.is_pinned(app) => (
                        if android_mode() { "keep_off" } else { "remove" },
                        if tablet_mode() || smart_dock() {
                            ui("Unpin from taskbar", "Открепить от панели")
                        } else {
                            "Unpin from dock"
                        },
                    ),
                    0 => (
                        if android_mode() { "keep" } else { "add" },
                        if tablet_mode() || smart_dock() {
                            ui("Pin to taskbar", "Закрепить на панели")
                        } else {
                            "Pin to dock"
                        },
                    ),
                    1 if self.is_on_home(app) => {
                        ("home", ui("Remove from home", "Убрать с главного экрана"))
                    }
                    1 => (
                        if android_mode() { "add_home" } else { "home" },
                        ui("Add to home screen", "На главный экран"),
                    ),
                    n => {
                        if let Some(action) = app.actions.get(n - 2) {
                            (action_icon(&action.name), action.name.as_str())
                        } else {
                            let title = &windows[n - 2 - app.actions.len()].1;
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
                },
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
    fn android_shortcut_groups_clear_the_anchor_and_system_bars() {
        if !config::android_test() {
            return;
        }
        let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
        let mut app = shell.terminal_app.clone();
        app.actions = ["Новое окно", "Новое приватное окно", "Профили"]
            .into_iter()
            .map(|name| config::DesktopAction {
                name: name.into(),
                args: vec![],
            })
            .collect();
        for y in [396., 980.] {
            shell.open_app_menu(app.clone(), (860., y).into(), vec![]);
            let menu = shell.app_menu.as_mut().unwrap();
            let l = menu.layout(1920., 1080.);
            assert!(l.rect.y > top_inset() && l.rect.bottom() <= 1080. - 56.);
            assert!(l.rect.bottom() < y as f32 - 40. || l.rect.y > y as f32 + 65.);
            let separator = l.button(2).y - 4.;
            assert!(separator > l.button(1).bottom());
            assert_eq!(l.hit((860., f64::from(separator)).into()), None);
            assert!(!menu.highlight);
            menu.navigate(1, 1920., 1080.);
            assert!(menu.highlight);
            assert_eq!(menu.selected, 1);
        }
    }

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
