//! The chooser and the workspace use the same live component textures.
//! Drag and resize affect destination and crop only.
use super::{
    editor::{Action::*, Controls},
    *,
};
use crate::config::widgets::Tone;

fn store(cache: &mut LayerCache, key: u64, surface: Surface) {
    cache.store(CachedLayer {
        key,
        buffer: surface.to_memory_buffer(),
        surface,
    });
}
fn layer(frame: &mut OverlayFrame, buffer: MemoryRenderBuffer, pose: CardPlacement, clip: RectF) {
    let top = pose.unmap((clip.x as f64, clip.y as f64).into());
    let bottom = pose.unmap((clip.right() as f64, clip.bottom() as f64).into());
    let view = RectF {
        x: top.x as f32,
        y: top.y as f32,
        w: (bottom.x - top.x) as f32,
        h: (bottom.y - top.y) as f32,
    };
    if let Some(item) = LayerFrame::clipped(buffer, pose.source, view, pose) {
        frame.pieces.push((item, 1.));
    }
}
fn heading(size: f32) -> TextStyle {
    TextStyle {
        size,
        line_height: size * 1.14,
        tracking: -0.026 * size,
        ..TextStyle::title_medium()
    }
}

impl Shell {
    fn widget_buffer(&mut self, fonts: &mut Fonts, t: &Theme, id: &str) -> MemoryRenderBuffer {
        let timer = &self.home.timer;
        let percent = self.system_status.battery.as_ref().map(|b| b.percent);
        let focus = match self.home.pressed {
            Some(HomeHit::Focus(a)) => Some(a),
            _ => None,
        };
        let player = match self.home.pressed {
            Some(HomeHit::Player(a, rev)) if rev == self.media_revision => Some(a),
            _ => None,
        };
        let hash = KeyHash::new()
            .u64(t.cache_key())
            .u64(config::DESIGN_GENERATION.load(std::sync::atomic::Ordering::Relaxed));
        let key = match id {
            "focus" => hash
                .u32(timer.remaining())
                .u32(timer.minutes())
                .bool(timer.running())
                .bool(timer.engaged())
                .u32(match focus {
                    None => 0,
                    Some(FocusAction::Reset) => 1,
                    Some(FocusAction::Toggle) => 2,
                    Some(FocusAction::Preset(n)) => n + 3,
                }),
            "player" => hash
                .u64(self.media_revision)
                .u32(player.map_or(0, |p| p as u32 + 1)),
            "analog" | "clock" => hash.str(&self.clock),
            "date" => hash.str(&self.calendar.now.date_text()),
            "battery" => hash.u32(percent.unwrap_or(255) as u32),
            _ => hash
                .str(&self.clock)
                .str(&self.calendar.now.date_text())
                .u32(percent.unwrap_or(255) as u32),
        }
        .finish();
        if let Some(cache) = self.home.board.textures.get_mut(id) {
            if cache.select(key) {
                return cache.as_ref().unwrap().buffer.clone();
            }
        }
        let RectF { w, h, .. } = base(id);
        let mut s = Surface::new(w as u32, h as u32);
        let battery = || {
            percent.map_or_else(
                || ui("Unavailable", "Недоступно").to_string(),
                |n| format!("{n}%"),
            )
        };
        match id {
            "analog" => self.paint_dial(&mut s, fonts, t, (w / 2., h / 2., w / 2. - 2.)),
            "clock" => {
                s.fill_round_rect(0., 0., w, h, h / 2., t.primary_container);
                let mut style = heading(118.);
                style.kind = crate::graphics::text::FontKind::Clock;
                style.tracking = -5.;
                style.size *=
                    ((w - 52.) / fonts.text_width_styled(style, &self.clock).max(1.)).min(1.);
                fonts.draw_text_centered(
                    &mut s,
                    (w / 2., h / 2.),
                    style,
                    &self.clock,
                    t.on_primary_container,
                );
            }
            "date" => {
                s.fill_round_rect(0., 0., w, h, 40., t.tertiary_container);
                fonts.draw_icon_centered(
                    &mut s,
                    48.,
                    h / 2.,
                    "calendar_month",
                    36.,
                    t.on_tertiary_container,
                );
                let date = android::date(&self.calendar.now);
                let (weekday, month) = date.split_once(", ").unwrap_or(("", date.as_str()));
                for (line, y, style) in [
                    (weekday, 38., material::label()),
                    (month, 73., heading(26.)),
                ] {
                    let text = fit_text(fonts, style, line, w - 112.);
                    fonts.draw_text_role(
                        &mut s,
                        88.,
                        y - style.line_height / 2.,
                        style,
                        &text,
                        t.on_tertiary_container,
                    );
                }
            }
            "focus" => dial::paint(&mut s, fonts, t, timer, focus),
            "player" => {
                if let Some(p) = &self.player {
                    player::paint(&mut s, fonts, t, p, player);
                } else {
                    s.fill_round_rect(0., 0., w, h, 44., t.surface_container_high);
                    fonts.draw_icon_centered(&mut s, w / 2., 74., "music_note", 48., t.primary);
                    fonts.draw_text_centered(
                        &mut s,
                        (w / 2., 136.),
                        material::body(),
                        ui("No media playing", "Нет воспроизведения"),
                        t.on_surface_variant,
                    );
                }
            }
            "battery" => {
                s.fill_round_rect(0., 0., w, h, 44., t.secondary_container);
                fonts.draw_text_centered(
                    &mut s,
                    (w / 2., 34.),
                    material::label(),
                    self.home.board.label(id),
                    t.on_secondary_container,
                );
                fonts.draw_text_centered(
                    &mut s,
                    (w / 2., 83.),
                    heading(if percent.is_some() { 46. } else { 23. }),
                    &battery(),
                    t.on_secondary_container,
                );
                if let Some(n) = percent {
                    s.fill_round_rect(
                        30.,
                        122.,
                        w - 60.,
                        12.,
                        6.,
                        Theme::with_alpha(t.on_secondary_container, 0.2),
                    );
                    let fill = (w - 60.) * n.min(100) as f32 / 100.;
                    if fill > 0. {
                        s.fill_round_rect(30., 122., fill, 12., 6., t.on_secondary_container);
                    }
                }
            }
            _ => {
                let def = self
                    .home
                    .board
                    .store
                    .catalog
                    .iter()
                    .find(|(name, _)| name == id)
                    .map(|(_, d)| d);
                let (bg, ink) = match def.map_or(Tone::Surface, |d| d.tone) {
                    Tone::Primary => (t.primary_container, t.on_primary_container),
                    Tone::Secondary => (t.secondary_container, t.on_secondary_container),
                    Tone::Tertiary => (t.tertiary_container, t.on_tertiary_container),
                    Tone::Surface => (t.surface_container_high, t.on_surface),
                };
                s.fill_round_rect(0., 0., w, h, 44., bg);
                let icon = def.map_or("widgets", |d| d.icon.as_str());
                let x = if icon.is_empty() {
                    28.
                } else {
                    fonts.draw_icon_centered(&mut s, 39., 40., icon, 26., ink);
                    63.
                };
                let title = fit_text(
                    fonts,
                    material::label(),
                    self.home.board.label(id),
                    w - x - 24.,
                );
                fonts.draw_text_role(
                    &mut s,
                    x,
                    40. - material::label().line_height / 2.,
                    material::label(),
                    &title,
                    ink,
                );
                let value = def.map_or_else(
                    || id.to_string(),
                    |d| {
                        d.text
                            .replace("{date}", &android::date(&self.calendar.now))
                            .replace("{time}", &self.clock)
                            .replace("{battery}", &battery())
                    },
                );
                let style = heading(26.);
                let mut rest = value.as_str();
                for row in 0..3 {
                    let mut line = fit_text(fonts, style, rest, w - 56.);
                    let mut next = "";
                    if row < 2 && line != rest {
                        let prefix = line.trim_end_matches('…');
                        let len = prefix.rfind(' ').filter(|n| *n > 0).unwrap_or(prefix.len());
                        if let Some(tail) = rest.get(len..) {
                            next = tail.trim_start();
                            line.truncate(len);
                        }
                    }
                    fonts.draw_text_role(&mut s, 28., 61. + row as f32 * 31., style, &line, ink);
                    rest = next;
                    if rest.is_empty() {
                        break;
                    }
                }
            }
        }
        let cache = self.home.board.textures.entry(id.to_owned()).or_default();
        store(cache, key, s);
        cache.as_ref().unwrap().buffer.clone()
    }

    pub(in crate::shell::home) fn append_board(
        &mut self,
        frame: &mut OverlayFrame,
        l: HomeLayout,
        fonts: &mut Fonts,
        t: &Theme,
    ) {
        if self.home.remove_target {
            return;
        }
        let area = layout::page_view(canvas(l));
        let selected = self.home.board.edit.as_ref().and_then(|e| e.selected);
        let n = self.home.board.slots().unwrap_or_default().len();
        for i in (0..n).filter(|i| Some(*i) != selected).chain(selected) {
            let slot = &self.home.board.slots().unwrap()[i];
            let pose = self.widget_pose(slot, l);
            if pose.target.right() <= area.x || pose.target.x >= area.right() {
                continue;
            }
            let id = slot.id.clone();
            let buffer = self.widget_buffer(fonts, t, &id);
            layer(frame, buffer, pose, area);
            if selected == Some(i) {
                let (w, h) = (pose.source.w, pose.source.h);
                let key = KeyHash::new().u64(t.cache_key()).f32(w).f32(h).finish();
                let cache = &mut self.home.board.outline;
                if !cache.select(key) {
                    let mut s = Surface::new(w as u32, h as u32);
                    s.stroke_round_rect(3., 3., w - 6., h - 6., 32., 6., t.on_primary);
                    s.stroke_round_rect(3., 3., w - 6., h - 6., 32., 3., t.primary);
                    s.circle(w - 21., h - 21., 21., t.on_primary);
                    s.circle(w - 21., h - 21., 18., t.primary);
                    fonts.draw_icon_centered(
                        &mut s,
                        w - 21.,
                        h - 21.,
                        "open_in_full",
                        22.,
                        t.on_primary,
                    );
                    store(cache, key, s);
                }
                layer(frame, cache.as_ref().unwrap().buffer.clone(), pose, area);
            }
        }
    }

    pub fn render_widget_editor(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
    ) -> OverlayFrame {
        let progress = self
            .home
            .board
            .entry
            .as_ref()
            .map_or(1., |s| s.value().clamp(0., 1.));
        let mut frame = if self
            .home
            .board
            .edit
            .as_ref()
            .is_some_and(|e| e.picker.is_some())
        {
            OverlayFrame::single(
                self.scrim_buffer(t),
                (0., 0.).into(),
                Some((w as i32, h as i32).into()),
                0.42 * progress,
            )
        } else {
            OverlayFrame { pieces: vec![] }
        };
        let board = &mut self.home.board;
        let e = board.edit.as_ref().unwrap();
        let controls = Controls::new(board, w, h);
        let panel = controls.panel;
        let pose = board.placement(panel);
        let mut hash = KeyHash::new()
            .u64(t.cache_key())
            .f32(panel.w)
            .f32(panel.h)
            .u32(self.home.page as u32)
            .u32(e.picker.unwrap_or(LIMIT + 16) as u32)
            .str(e.error.unwrap_or(""))
            .bool(e.selected.is_some());
        for slot in &e.slots {
            hash = hash.str(&slot.id);
        }
        let key = hash.finish();
        if !board.panel.select(key) {
            let mut s = Surface::new(panel.w.ceil() as u32, panel.h.ceil() as u32);
            s.fill_round_rect(0., 0., panel.w, panel.h, 36., t.surface_container_high);
            s.stroke_round_rect(
                0.75,
                0.75,
                panel.w - 1.5,
                panel.h - 1.5,
                36.,
                1.5,
                t.outline_variant,
            );
            let cx = panel.w / 2.;
            if let Some(i) = e.picker {
                fonts.draw_text_role(
                    &mut s,
                    28.,
                    18.,
                    heading(28.),
                    ui("Widgets", "Виджеты"),
                    t.on_surface,
                );
                let instructions = ui("Select or drag to Home", "Выберите или перетащите на экран");
                let pages = board.count().div_ceil(controls.capacity);
                let counter = if pages == 1 {
                    instructions.to_owned()
                } else if panel.w > 464. {
                    format!(
                        "{instructions}   ·   {} / {pages}",
                        1 + i / controls.capacity
                    )
                } else {
                    format!("{} / {pages}", 1 + i / controls.capacity)
                };
                let counter = fit_text(
                    fonts,
                    material::body(),
                    e.error.unwrap_or(&counter),
                    panel.w - 138.,
                );
                fonts.draw_text_centered(
                    &mut s,
                    (cx, panel.h - 34.),
                    material::body(),
                    &counter,
                    if e.error.is_some() {
                        t.error
                    } else {
                        t.on_surface_variant
                    },
                );
            } else {
                let hint = if e.selected.is_some() {
                    ui(
                        "Drag to move · Pull corner to resize",
                        "Перетащите виджет или потяните за угол",
                    )
                } else {
                    ui("Select a widget or add one", "Выберите или добавьте виджет")
                };
                let title = format!("{}   ·   {}", self.home.page + 1, e.error.unwrap_or(hint));
                let title = fit_text(fonts, material::label(), &title, panel.w - 34.);
                fonts.draw_text_centered(
                    &mut s,
                    (cx, 21.),
                    material::label(),
                    &title,
                    if e.error.is_some() {
                        t.error
                    } else {
                        t.on_surface_variant
                    },
                );
            }
            for &(action, r) in &controls.buttons {
                let (x, y) = (r.x - panel.x, r.y - panel.y);
                let (cx, cy) = (x + r.w / 2., y + r.h / 2.);
                if let Pick(i) = action {
                    let chosen = Some(i) == e.picker;
                    let id = board.id(i);
                    let active = e.slots.iter().any(|slot| slot.id == id);
                    let radius = if chosen { 24. } else { 32. };
                    s.fill_round_rect(
                        x,
                        y,
                        r.w,
                        r.h,
                        radius,
                        if chosen {
                            t.surface_container_lowest
                        } else {
                            t.surface_container
                        },
                    );
                    if chosen {
                        s.stroke_round_rect(
                            x + 1.5,
                            y + 1.5,
                            r.w - 3.,
                            r.h - 3.,
                            radius,
                            3.,
                            t.primary,
                        );
                    }
                    let label = fit_text(fonts, material::label(), board.label(id), r.w - 52.);
                    fonts.draw_text_centered(
                        &mut s,
                        (cx - 10., y + r.h - 24.),
                        material::label(),
                        &label,
                        t.on_surface,
                    );
                    fonts.draw_icon_centered(
                        &mut s,
                        x + r.w - 26.,
                        y + r.h - 24.,
                        if active { "check" } else { "add" },
                        20.,
                        t.primary,
                    );
                    continue;
                }
                let icon = match action {
                    Add => "add",
                    Prev => "chevron_left",
                    Next => "chevron_right",
                    Shrink => "remove",
                    Grow => "add",
                    Remove => "delete",
                    Reset => "restore",
                    Cancel => "close",
                    Done => "check",
                    Pick(_) => unreachable!(),
                };
                let (bg, fg) = match action {
                    Done | Add => (t.primary, t.on_primary),
                    Remove | Grow | Shrink if e.selected.is_none() => {
                        (t.surface_container, Theme::with_alpha(t.on_surface, 0.36))
                    }
                    Remove => (t.error_container, t.on_error_container),
                    _ => (t.secondary_container, t.on_secondary_container),
                };
                s.fill_round_rect(x, y, r.w, r.h, if action == Add { 14. } else { 22. }, bg);
                fonts.draw_icon_centered(
                    &mut s,
                    cx,
                    cy,
                    if action == Add { "widgets" } else { icon },
                    24.,
                    fg,
                );
            }
            store(&mut board.panel, key, s);
        }
        let screen = RectF { x: 0., y: 0., w, h };
        layer(
            &mut frame,
            board.panel.as_ref().unwrap().buffer.clone(),
            pose,
            screen,
        );
        for (action, r) in controls.buttons {
            if let Pick(i) = action {
                let id = self.home.board.id(i).to_owned();
                let source = base(&id);
                let scale = ((r.w - 24.) / source.w)
                    .min((r.h - 64.) / source.h)
                    .clamp(0.01, 1.);
                let (pw, ph) = (source.w * scale, source.h * scale);
                let target = pose.map_rect(RectF {
                    x: r.x + (r.w - pw) / 2.,
                    y: r.y + (r.h - 38. - ph) / 2.,
                    w: pw,
                    h: ph,
                });
                let buffer = self.widget_buffer(fonts, t, &id);
                layer(&mut frame, buffer, CardPlacement { source, target }, screen);
            }
        }
        frame
    }
}
