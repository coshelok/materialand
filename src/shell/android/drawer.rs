//! All apps. The background stretches a single opaque pixel, the typing
//! surface is only the field and tabs. App textures remain independently
//! scrollable. The alphabet is computed once for each catalog snapshot.
use super::*;

const GRID_READY: usize = usize::MAX;

#[derive(Default)]
pub(in crate::shell) struct Drawer {
    // None until the catalog worker has delivered the real icon set.
    pub(in crate::shell) prepared: Option<(u64, usize)>,
    background: LayerCache,
    header: LayerCache,
    query: LayerCache,
    message: LayerCache,
    alphabet: std::cell::OnceCell<Vec<(char, usize)>>,
    rail: LayerCache,
    bubble: LayerCache,
    header_edge: LayerCache,
    nav_fade: LayerCache,
}

pub(crate) fn drawer_buttons(w: f32, h: f32) -> impl Iterator<Item = (LauncherHit, RectF)> {
    let field = search_rect(w, h);
    let wide = launcher_card(w, h).w >= 540.;
    [
        (LauncherHit::Dismiss, field.x - 42.),
        (LauncherHit::Settings, field.right() + 42.),
    ]
    .into_iter()
    .filter(move |_| wide)
    .map(move |(action, cx)| {
        (
            action,
            RectF {
                x: cx - 28.,
                y: field.y + (field.h - 56.) / 2.,
                w: 56.,
                h: 56.,
            },
        )
    })
}

fn piece(layer: &LayerCache, r: RectF) -> (LayerFrame, f32) {
    let buffer = layer.as_ref().unwrap().buffer.clone();
    (
        LayerFrame {
            buffer,
            loc: (f64::from(r.x), f64::from(r.y)).into(),
            source: None,
            size: Some((r.w.ceil() as i32, r.h.ceil() as i32).into()),
            rounded: None,
        },
        1.,
    )
}

fn store(layer: &mut LayerCache, key: u64, surface: Surface) {
    let buffer = surface.to_memory_buffer();
    layer.store(CachedLayer {
        key,
        surface,
        buffer,
    });
}

impl Shell {
    /// Keep moving rows out of the three-button bar and gesture handle.
    /// Stretch a single column of color across the sheet on the GPU.
    pub(in crate::shell) fn drawer_navigation_fade(
        &mut self,
        theme: &Theme,
        card: RectF,
        progress: f32,
    ) -> Option<(LayerFrame, f32)> {
        let height = card.h.min(if button_navigation() { 96. } else { 48. });
        let distance = progress * card.h;
        if distance < height || progress >= 1. {
            return None;
        }
        let key = theme.cache_key();
        if !self.drawer.nav_fade.select(key) {
            let mut s = Surface::new(1, 96);
            let c = theme.surface_container_low;
            s.vertical_gradient(0., 0., 1., 56., Theme::with_alpha(c, 0.), c);
            s.fill_round_rect(0., 56., 1., 40., 0., c);
            store(&mut self.drawer.nav_fade, key, s);
        }
        let bounds = RectF {
            y: card.bottom() - height,
            h: height,
            ..card
        };
        let opacity = crate::motion::smooth_opacity((distance - height) / 32.)
            * crate::motion::smooth_opacity((card.h - distance) / height.max(1.));
        Some((piece(&self.drawer.nav_fade, bounds).0, opacity * 0.96))
    }

    /// Prepare just the initially visible cells, yielding between small
    /// batches. There is no view change, upload or frame request here.
    pub(crate) fn prepare_app_grid(
        &mut self,
        fonts: &mut Fonts,
        theme: &Theme,
        w: f32,
        h: f32,
        budget: std::time::Duration,
    ) -> bool {
        let Some((previous, cursor)) = self.drawer.prepared else {
            return false;
        };
        if !android_mode()
            || !self.home_active
            || !self.grid_visible()
            || self.launcher_open
            || self.quick_settings_open
            || self.editing_widgets()
        {
            return false;
        }
        let key = KeyHash::new().u64(theme.cache_key()).f32(w).f32(h).finish();
        if previous == key && cursor == GRID_READY {
            return false;
        }
        let layout = self.result_layout(w, h);
        let results = self.search_results();
        let end = layout.visible(0., results.len()).end;
        let mut next = if previous == key { cursor } else { 0 };
        let start = std::time::Instant::now();
        while next < end {
            if let SearchItem::App(i) = results[next] {
                self.app_tile(fonts, theme, &self.apps[i].clone(), 1., false, false);
            }
            next += 1;
            if start.elapsed() >= budget {
                break;
            }
        }
        self.drawer.prepared = Some((key, if next < end { next } else { GRID_READY }));
        next < end
    }

    fn alphabet(&self) -> &[(char, usize)] {
        self.drawer.alphabet.get_or_init(|| {
            let mut letters = Vec::new();
            for (slot, item) in self.search_results().iter().enumerate() {
                let SearchItem::App(index) = *item else {
                    continue;
                };
                let Some(app) = self.apps.get(index) else {
                    continue;
                };
                let first = app.name.trim_start().chars().next().unwrap_or('#');
                let ch = if first.is_alphabetic() {
                    first.to_uppercase().next().unwrap_or(first)
                } else {
                    '#'
                };
                if letters.last().is_none_or(|&(c, _)| c != ch) {
                    letters.push((ch, slot));
                }
            }
            letters
        })
    }

    pub(in crate::shell) fn alphabet_opacity(progress: f32) -> f32 {
        crate::motion::smooth_opacity((progress - 0.18) / 0.58)
    }

    pub(in crate::shell) fn alphabet_rect(&self, w: f32, h: f32) -> Option<RectF> {
        let card = launcher_card(w, h);
        if !android_mode() || !self.grid_visible() || card.w < 560. {
            return None;
        }
        let view = launcher_viewport(w, h);
        let count = self.alphabet().len();
        if count < 2 || view.h < 120. || view.right() + 49. > card.right() {
            return None;
        }
        let height = (count as f32 * 32.).min(view.h);
        Some(RectF {
            x: view.right() + 5.,
            y: view.y + (view.h - height) / 2.,
            w: 44.,
            h: height,
        })
    }

    pub(crate) fn follow_alphabet(&mut self, w: f32, h: f32, p: Point<f64, Logical>) {
        let Some(rail) = self.alphabet_rect(w, h) else {
            return;
        };
        let letters = self.alphabet();
        let index =
            (((p.y as f32 - rail.y) / rail.h).clamp(0., 1.) * letters.len() as f32) as usize;
        let slot = letters[index.min(letters.len() - 1)].1;
        let layout = self.result_layout(w, h);
        self.cancel_result_press();
        self.press_search = Some(LauncherHit::Alphabet);
        self.launcher_selection = Some(slot);
        let scroll = (layout.rect(slot, 0.).y - layout.viewport.y)
            .min(layout.scroll_max(self.search_results().len()));
        // Keep the highlighted letter under the pointer; no catch-up on release.
        self.launcher_scroll_target = scroll;
        self.launcher_scroll.snap(scroll);
    }

    /// During an index drag the pointer covers the active letter. Echo
    /// that actual group beside the rail until the user lets go.
    pub(in crate::shell) fn alphabet_bubble(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        placement: crate::shell::placement::CardPlacement,
    ) -> Option<(LayerFrame, f32)> {
        let r = self.alphabet_rect(w, h)?;
        let selected = self.launcher_selection?;
        let letters = self.alphabet();
        let active = letters
            .partition_point(|&(_, start)| start <= selected)
            .saturating_sub(1);
        let letter = letters[active].0;
        let y = r.y + r.h * (active as f32 + 0.5) / letters.len() as f32;
        let side = r.h.min(70.);
        let bounds = RectF {
            x: r.x - side - 8.,
            y: (y - side * 0.5).clamp(r.y, (r.bottom() - side).max(r.y)),
            w: side,
            h: side,
        };
        let key = KeyHash::new()
            .u64(t.cache_key())
            .u32(letter as u32)
            .f32(side)
            .finish();
        if !self.drawer.bubble.select(key) {
            let mut s = Surface::new(side as u32, side as u32);
            s.circle(side / 2., side / 2., side / 2., t.surface_container_low);
            s.circle(side / 2., side / 2., side / 2. - 3., t.primary);
            fonts.draw_text_centered(
                &mut s,
                (side / 2., side / 2.),
                TextStyle {
                    size: 32.,
                    line_height: 40.,
                    ..TextStyle::title_medium()
                },
                &letter.to_string(),
                t.on_primary,
            );
            store(&mut self.drawer.bubble, key, s);
        }
        Some(piece(&self.drawer.bubble, placement.map_rect(bounds)))
    }

    fn paint_alphabet(&mut self, fonts: &mut Fonts, t: &Theme, r: RectF, w: f32, h: f32) {
        let layout = self.result_layout(w, h);
        let selected = self.launcher_selection.unwrap_or_else(|| {
            layout.first_visible(self.launcher_scroll(), self.search_results().len())
        });
        let letters = self.alphabet();
        let active = letters
            .partition_point(|&(_, start)| start <= selected)
            .saturating_sub(1);
        let key = KeyHash::new()
            .u64(t.cache_key())
            .u32(active as u32)
            .f32(r.h)
            .bool(self.press_search == Some(LauncherHit::Alphabet))
            .finish();
        if !self.drawer.rail.select(key) {
            let mut s = Surface::new(r.w as u32, r.h.ceil() as u32);
            let letters = self.alphabet();
            let step = r.h / letters.len() as f32;
            let skip = (22. / step).ceil() as usize;
            let label = TextStyle {
                size: 16.,
                line_height: 20.,
                ..material::label()
            };
            let cx = r.w / 2.;
            s.fill_round_rect(
                3.,
                0.,
                r.w - 6.,
                r.h,
                (r.w - 6.) / 2.,
                t.surface_container_high,
            );
            let cy = |i: usize| ((i as f32 + 0.5) * step).clamp(15., r.h - 15.);
            for (i, &(ch, _)) in letters.iter().enumerate().step_by(skip) {
                if (cy(i) - cy(active)).abs() < 22. {
                    continue;
                }
                fonts.draw_text_centered(
                    &mut s,
                    (cx, cy(i)),
                    label,
                    &ch.to_string(),
                    t.on_surface_variant,
                );
            }
            s.circle(
                cx,
                cy(active),
                if self.press_search == Some(LauncherHit::Alphabet) {
                    15.
                } else {
                    13.
                },
                t.primary,
            );
            fonts.draw_text_centered(
                &mut s,
                (cx, cy(active)),
                label,
                &letters[active].0.to_string(),
                t.on_primary,
            );
            store(&mut self.drawer.rail, key, s);
        }
    }

    pub(in crate::shell) fn drawer_surfaces(
        &mut self,
        pieces: &mut Vec<(LayerFrame, f32)>,
        t: &Theme,
        fonts: &mut Fonts,
        (w, h): (f32, f32),
        placement: crate::shell::placement::CardPlacement,
        key: u64,
    ) {
        let card = placement.source;
        let anim = placement.target;
        let fullscreen = config::design().launcher.fullscreen;
        let delta = anim.y - card.y;
        let moved = |r: RectF| placement.map_rect(r);
        let bg = t.cache_key();
        if !self.drawer.background.select(bg) {
            let mut s = Surface::new(1, 1);
            s.clear(t.surface_container_low);
            store(&mut self.drawer.background, bg, s);
        }
        // Extend beyond the bottom edge so only the leading corners
        // remain visible throughout pull, reversal and rebound.
        let bounds = RectF {
            h: anim.h
                + if fullscreen {
                    sheet_radius() + (-delta).max(0.)
                } else {
                    0.
                },
            ..anim
        };
        let (mut sheet, alpha) = piece(&self.drawer.background, bounds);
        if fullscreen {
            sheet.rounded = Some(RoundedClip {
                rect: bounds,
                radius: sheet_radius(),
            });
        }
        pieces.push((sheet, if fullscreen { 0.935 } else { alpha }));
        let field = search_rect(w, h);
        let left = (field.x - 82.).max(card.x);
        let view = self.result_layout(w, h).viewport;
        let toolbar = RectF {
            x: left,
            y: card.y,
            w: (card.w - 2. * (left - card.x)).max(1.),
            h: (view.y - card.y).max(1.),
        };
        if !self.drawer.header.select(key) {
            let mut s = Surface::new(toolbar.w.ceil() as u32, toolbar.h.ceil() as u32);
            self.paint_search_controls(&mut s, fonts, t, (w, h), (toolbar.x, toolbar.y));
            store(&mut self.drawer.header, key, s);
        }
        // The text and insertion cursor are the only pixels that usually
        // change on a keystroke. Reuse the surrounding controls and field.
        let query_key = KeyHash::new()
            .u64(bg)
            .f32(field.w)
            .f32(field.h)
            .u64(self.scope() as u64)
            .str(&self.launcher_query)
            .finish();
        if !self.drawer.query.select(query_key) {
            let mut s = Surface::new(field.w.ceil() as u32, field.h.ceil() as u32);
            self.paint_search_text(&mut s, fonts, t, (w, h), (field.x, field.y));
            store(&mut self.drawer.query, query_key, s);
        }
        let visible = if fullscreen {
            (1. - delta / card.h).clamp(0., 1.)
        } else {
            1.
        };
        let alpha = crate::motion::smooth_opacity(visible * 3.2);
        for (layer, rect) in [(&self.drawer.header, toolbar), (&self.drawer.query, field)] {
            pieces.push((piece(layer, moved(rect)).0, alpha));
        }
        // The fixed header gains a tonal edge as results pass below it.
        // Scroll is deliberately absent from the raster key.
        let raised = crate::motion::smooth_opacity(self.launcher_scroll() / field.h.max(1.));
        if raised > 0.001 {
            let edge = RectF {
                x: view.x,
                y: view.y - 3.,
                w: view.w,
                h: 2.,
            };
            let k = KeyHash::new().u64(bg).f32(edge.w).finish();
            if !self.drawer.header_edge.select(k) {
                let mut s = Surface::new(edge.w.ceil() as u32, 2);
                s.fill_round_rect(0., 0., edge.w, edge.h, 1., t.outline_variant);
                store(&mut self.drawer.header_edge, k, s);
            }
            pieces.push((
                piece(&self.drawer.header_edge, moved(edge)).0,
                raised * alpha * 0.7,
            ));
        }
        if self.search_results().is_empty() && view.h >= 40. {
            let (width, height) = (view.w.min(620.), view.h.min(220.));
            let bounds = RectF {
                x: view.x + (view.w - width) / 2.,
                y: view.y + (view.h - height) / 2.,
                w: width,
                h: height,
            };
            let k = KeyHash::new()
                .u64(bg)
                .f32(width)
                .f32(height)
                .u64(self.scope() as u64)
                .bool(self.launcher_query.trim().is_empty())
                .finish();
            if !self.drawer.message.select(k) {
                let mut s = Surface::new(width.ceil() as u32, height.ceil() as u32);
                self.paint_empty_search(
                    &mut s,
                    fonts,
                    t,
                    RectF {
                        x: 0.,
                        y: 0.,
                        w: width,
                        h: height,
                    },
                );
                store(&mut self.drawer.message, k, s);
            }
            pieces.push(piece(&self.drawer.message, moved(bounds)));
        }
        if let Some(rail) = self.alphabet_rect(w, h) {
            self.paint_alphabet(fonts, t, rail, w, h);
            let rail_alpha = Self::alphabet_opacity(visible);
            pieces.push((piece(&self.drawer.rail, moved(rail)).0, rail_alpha));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apps() -> Vec<AppEntry> {
        [
            'A', 'B', 'C', 'F', 'H', 'K', 'R', 'S', 'T', 'Z', 'А', 'В', 'К', 'Я',
        ]
        .into_iter()
        .flat_map(|ch| {
            (0..12).map(move |i| AppEntry {
                name: format!("{ch} test {i:02}"),
                icon: "terminal".into(),
                exec: "/invalid/dummy".into(),
                actions: Default::default(),
                terminal: false,
                search_terms: Default::default(),
                desktop_id: Some(format!("{ch}{i}.desktop")),
                desktop_file: None,
            })
        })
        .collect()
    }
    #[test]
    fn android_idle_work_is_incremental_and_stops_at_the_first_viewport() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(apps(), spec);
        let mut fonts = Fonts::load().unwrap();
        let mut prepare = |shell: &mut Shell, t: &Theme| {
            shell.prepare_app_grid(&mut fonts, t, 1920., 1080., std::time::Duration::ZERO)
        };
        let t = spec.light();
        assert!(!prepare(&mut shell, &t));
        assert!(shell.app_tiles.is_empty());
        shell.set_app_icons(Default::default());
        let visible = shell
            .result_layout(1920., 1080.)
            .visible(0., shell.apps.len())
            .end;
        assert!(prepare(&mut shell, &t));
        assert_eq!(shell.app_tiles.len(), 1);
        shell.launcher_open = true;
        assert!(!prepare(&mut shell, &t));
        assert_eq!(shell.app_tiles.len(), 1);
        shell.launcher_open = false;
        for i in 2..=visible {
            assert_eq!(prepare(&mut shell, &t), i < visible);
            assert_eq!(shell.app_tiles.len(), i);
        }
        assert!(!prepare(&mut shell, &t));
        assert!(prepare(&mut shell, &spec.dark()));
        shell.set_app_icons(Default::default());
        assert!(prepare(&mut shell, &spec.dark()));
        assert_eq!(shell.app_tiles.len(), 1);
    }

    #[test]
    fn android_drawer_hides_known_alias_without_breaking_pins_or_index() {
        if !config::android_test() {
            return;
        }
        let app = |name: &str, id: &str, icon: &str| AppEntry {
            name: name.into(),
            desktop_id: Some(id.into()),
            icon: icon.into(),
            exec: "/invalid/dummy".into(),
            terminal: false,
            actions: Default::default(),
            search_terms: Default::default(),
            desktop_file: None,
        };
        let local = app("AIMP", "aimp.desktop", "aimp");
        let packaged = app("AIMP", "ru.aimp.app.desktop", "ru.aimp.app");
        let other = app("AIMP", "other.desktop", "other");
        let beta = app("Beta", "beta.desktop", "beta");
        let mut shell = Shell::new_pending_icons(
            vec![local.clone(), packaged.clone(), other.clone(), beta.clone()],
            ThemeSpec::default(),
        );
        assert_eq!(shell.search_results().len(), 3);
        assert_eq!(shell.result_app(0), Some(&local));
        assert_eq!(shell.result_app(1), Some(&other));
        assert_eq!(shell.result_app(2), Some(&beta));
        assert_eq!(shell.alphabet(), &[('A', 0), ('B', 2)]);
        assert_eq!(
            shell.catalog_app(&packaged.identity()),
            Some(packaged.clone())
        );
        assert_eq!(shell.pin_choices().count(), 3);
        if !shell.is_pinned(&local) {
            shell.toggle_pin(local.clone()).unwrap();
        }
        shell.toggle_pin(packaged.clone()).unwrap();
        // Two saved choices must both remain individually removable.
        assert_eq!(shell.pin_choices().count(), 4);
        shell.toggle_pin(local.clone()).unwrap();
        assert!(shell
            .pin_choices()
            .any(|(app, pin)| app == &packaged && pin));
        assert!(!shell.pin_choices().any(|(app, _)| app == &local));
        assert!(shell.pin_choices().any(|(app, _)| app == &other));
        shell.toggle_pin(packaged.clone()).unwrap();
        shell.launcher_push('A');
        assert!(!shell.search_results().contains(&SearchItem::App(1)));
        shell.clear_launcher_query();
        shell.replace_apps(vec![packaged.clone(), beta], shell.terminal_app.clone());
        assert_eq!(shell.result_app(0), Some(&packaged));
        assert_eq!(shell.alphabet(), &[('A', 0), ('B', 1)]);
    }

    #[test]
    fn android_alphabet_uses_real_group_starts_hits_and_clamps_the_last_row() {
        if !config::android_test() {
            return;
        }
        let mut s = Shell::new_pending_icons(apps(), ThemeSpec::default());
        for (w, h) in [
            (640., 480.),
            (800., 600.),
            (1366., 768.),
            (1920., 1080.),
            (2560., 1440.),
        ] {
            let rail = s.alphabet_rect(w, h).unwrap();
            let layout = s.result_layout(w, h);
            assert!(rail.x > layout.viewport.right() && rail.right() <= w);
            let count = s.alphabet().len();
            for i in 0..count {
                let p = (
                    (rail.x + 12.) as f64,
                    (rail.y + rail.h * (i as f32 + 0.5) / count as f32) as f64,
                )
                    .into();
                assert_eq!(s.launcher_hit(w, h, p), LauncherHit::Alphabet);
                s.follow_alphabet(w, h, p);
                let slot = i * 12;
                assert_eq!(s.launcher_selection, Some(slot));
                let r = layout.rect(slot, s.launcher_scroll());
                assert!(
                    r.y >= layout.viewport.y - 0.1 && r.bottom() <= layout.viewport.bottom() + 0.1
                );
                let p = ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into();
                assert_eq!(s.launcher_hit(w, h, p), LauncherHit::Tile(slot));
            }
        }
        s.launcher_push('A');
        assert!(s.alphabet_rect(1920., 1080.).is_none());
        s.clear_launcher_query();
        s.replace_apps(vec![], s.terminal_app.clone());
        assert!(s.alphabet_rect(1920., 1080.).is_none());
    }
    #[test]
    #[ignore = "CPU-only Android search benchmark, run with MATERIALAND_ANDROID_FIXTURE=1 and --nocapture"]
    fn android_search_typing_cpu() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(apps(), spec);
        let theme = spec.dark();
        let mut fonts = Fonts::load().unwrap();
        shell.set_reduce_motion(true);
        shell.launcher_open = true;
        shell.set_launcher_open(true);
        let mut render = |s: &mut Shell| {
            std::hint::black_box(s.render_launcher(&theme, &mut fonts, 1920., 1080., 1., None));
        };
        render(&mut shell);
        let mut times = Vec::new();
        // The first pass establishes the text and texture working set.
        for pass in 0..=10 {
            shell.clear_launcher_query();
            for c in "testz<<t".chars() {
                let start = std::time::Instant::now();
                if c == '<' {
                    shell.launcher_backspace(false);
                } else {
                    shell.launcher_push(c);
                }
                render(&mut shell);
                let elapsed = start.elapsed().as_micros();
                if pass == 0 {
                    eprintln!("first pass {:?} {elapsed} us", shell.launcher_query);
                } else {
                    times.push(elapsed);
                }
            }
        }
        times.sort_unstable();
        for p in [50, 95, 99] {
            eprintln!(
                "typing n={} p{p} {} us",
                times.len(),
                times[(times.len() * p).div_ceil(100) - 1]
            );
        }
    }

    #[test]
    fn android_typing_reuses_backdrop_and_app_textures_at_full_hd() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut s = Shell::new_pending_icons(apps(), spec);
        let t = spec.dark();
        let mut fonts = Fonts::load().unwrap();
        s.set_reduce_motion(true);
        s.launcher_open = true;
        s.set_launcher_open(true);
        let render =
            |s: &mut Shell, f: &mut Fonts| s.render_launcher(&t, f, 1920., 1080., 1., None);
        render(&mut s, &mut fonts);
        let base = s
            .drawer
            .background
            .as_ref()
            .unwrap()
            .surface
            .pixmap
            .data()
            .as_ptr();
        let icon = |s: &Shell| {
            s.app_tiles[&s.apps[0].identity()][0]
                .surface
                .pixmap
                .data()
                .as_ptr()
        };
        let initial = icon(&s);
        let mut header_pixels = None;
        for c in "testz".chars() {
            let previous = s.search_rows.rasters;
            s.launcher_push(c);
            render(&mut s, &mut fonts);
            assert!(
                s.launcher_layer.as_ref().is_none(),
                "allocated fullscreen raster"
            );
            assert_eq!(
                s.drawer
                    .background
                    .as_ref()
                    .unwrap()
                    .surface
                    .pixmap
                    .data()
                    .as_ptr(),
                base
            );
            let header = &s.drawer.header.as_ref().unwrap().surface;
            assert!(header.width() <= 1030 && header.pixmap.height() <= 182);
            let pixels = header.pixmap.data().as_ptr();
            assert_eq!(pixels, *header_pixels.get_or_insert(pixels));
            let field = &s.drawer.query.as_ref().unwrap().surface;
            assert!(field.width() <= 864 && field.pixmap.height() <= 64);
            // The cache can retain earlier queries. Each render still
            // rasterizes at most the visible rows, even on a cold search.
            s.search_rows.assert_bounded();
            assert!(s.search_rows.rasters - previous < 15);
        }
        assert!(s.drawer.message.as_ref().is_some());
        let rasters = s.search_rows.rasters;
        s.launcher_backspace(false);
        render(&mut s, &mut fonts);
        assert_eq!(
            s.search_rows.rasters, rasters,
            "backspace should reuse the previous rows"
        );
        s.clear_launcher_query();
        render(&mut s, &mut fonts);
        assert_eq!(icon(&s), initial);
    }

    #[test]
    fn android_opening_drawer_cannot_launch_from_a_hidden_row_edge() {
        if !config::android_test() {
            return;
        }
        let mut s = Shell::new_pending_icons(apps(), ThemeSpec::default());
        let (w, h) = (1920., 1080.);
        s.launcher_open = true;
        let r = s.result_layout(w, h).rect(0, 0.);
        let at = |y| (f64::from(r.x + r.w / 2.), f64::from(r.y + y)).into();
        s.drag_launcher(0.45);
        assert_eq!(s.launcher_hit(w, h, at(2.)), LauncherHit::Inside);
        assert_eq!(s.launcher_hit(w, h, at(r.h / 2.)), LauncherHit::Tile(0));
        s.drag_launcher(1.);
        assert_eq!(s.launcher_hit(w, h, at(2.)), LauncherHit::Tile(0));
    }

    #[test]
    fn android_connected_results_keep_order_and_round_only_group_boundaries() {
        if !config::android_test() {
            return;
        }
        let mut shell = Shell::new_pending_icons(apps(), ThemeSpec::default());
        shell.launcher_open = true;
        shell.drag_launcher(1.);
        shell.launcher_push('t');
        let (w, h) = (1920., 1080.);
        let layout = shell.result_layout(w, h);
        let destinations = [
            SearchItem::App(0),
            SearchItem::App(1),
            SearchItem::App(2),
            SearchItem::Window(0),
            SearchItem::Setting(0),
            SearchItem::Setting(1),
        ];
        let outer = material::CARD_RADIUS;
        let corners = [
            (outer, 6.),
            (6., 6.),
            (6., outer),
            (outer, outer),
            (outer, 6.),
            (6., outer),
        ];
        for (i, pair) in corners.into_iter().enumerate() {
            assert_eq!(layout.for_result(&destinations, i).row_radii, pair);
        }
        let items = shell.search_results();
        let first = items
            .windows(2)
            .position(|pair| matches!(pair, [SearchItem::App(_), SearchItem::App(_)]))
            .unwrap();
        let r = layout.rect(first, 0.);
        let point = |dy| (f64::from(r.x + 4.), f64::from(r.y + dy)).into();
        assert_eq!(shell.launcher_hit(w, h, point(4.)), LauncherHit::Inside);
        assert_eq!(
            shell.launcher_hit(w, h, point(r.h - 4.)),
            LauncherHit::Tile(first)
        );
        let field = search_rect(w, h);
        let corner = (f64::from(field.x + 1.), f64::from(field.y + 1.)).into();
        assert_eq!(shell.launcher_hit(w, h, corner), LauncherHit::Inside);
    }

    #[test]
    fn android_index_drag_echoes_the_actual_letter_and_reuses_the_scrolled_header() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let mut fonts = Fonts::load().unwrap();
        let spec = ThemeSpec::default();
        for n in [24, 168] {
            let mut list = apps();
            list.truncate(n);
            let mut shell = Shell::new_pending_icons(list, spec);
            shell.launcher_open = true;
            shell.set_reduce_motion(true);
            shell.set_launcher_open(true);
            let rail = shell.alphabet_rect(w, h).unwrap();
            let point = (f64::from(rail.x + 12.), f64::from(rail.bottom() - 1.)).into();
            shell.follow_alphabet(w, h, point);
            let draw =
                |s: &mut Shell, f: &mut Fonts| s.render_launcher(&spec.light(), f, w, h, 1., None);
            let frame = draw(&mut shell, &mut fonts);
            let bubble = &frame.pieces.last().unwrap().0;
            let size = bubble.size.unwrap();
            assert!(bubble.loc.x + size.w as f64 <= f64::from(rail.x));
            assert!(bubble.loc.y >= f64::from(rail.y));
            assert!(bubble.loc.y + size.h as f64 <= f64::from(rail.bottom()) + 0.01);
            shell.press_search = None;
            assert_eq!(
                draw(&mut shell, &mut fonts).pieces.len() + 1,
                frame.pieces.len()
            );
            if n > 24 {
                let edge = shell
                    .drawer
                    .header_edge
                    .as_ref()
                    .unwrap()
                    .surface
                    .pixmap
                    .data()
                    .as_ptr();
                let header = shell
                    .drawer
                    .header
                    .as_ref()
                    .unwrap()
                    .surface
                    .pixmap
                    .data()
                    .as_ptr();
                shell.scroll_launcher(w, h, -17.);
                draw(&mut shell, &mut fonts);
                assert_eq!(
                    edge,
                    shell
                        .drawer
                        .header_edge
                        .as_ref()
                        .unwrap()
                        .surface
                        .pixmap
                        .data()
                        .as_ptr()
                );
                assert_eq!(
                    header,
                    shell
                        .drawer
                        .header
                        .as_ref()
                        .unwrap()
                        .surface
                        .pixmap
                        .data()
                        .as_ptr()
                );
            }
        }
    }

    #[test]
    fn android_pressed_row_keeps_the_same_crop_size_and_reveal() {
        if !config::android_test() {
            return;
        }
        let mut fonts = Fonts::load().unwrap();
        let spec = ThemeSpec::default();
        let (w, h) = (1920., 1080.);
        let mut shell = Shell::new_pending_icons(apps(), spec);
        shell.launcher_open = true;
        shell.drag_launcher(0.52);
        let draw =
            |s: &mut Shell, f: &mut Fonts| s.render_launcher(&spec.light(), f, w, h, 0.52, None);
        for query in ["", "t"] {
            for c in query.chars() {
                shell.launcher_push(c);
            }
            shell.scroll_launcher(w, h, 26.);
            shell.follow_touchpad_scroll();
            let before = draw(&mut shell, &mut fonts);
            shell.press_begin(PressKey::Launcher(0), (42., 36.), 64., 0.9);
            let pressed = draw(&mut shell, &mut fonts);
            assert_eq!(before.pieces.len(), pressed.pieces.len());
            let rows = |f: &OverlayFrame| {
                f.pieces
                    .iter()
                    .filter(|(l, _)| l.source.is_some())
                    .map(|(l, a)| (l.loc, l.size, l.source, *a))
                    .collect::<Vec<_>>()
            };
            let original = rows(&before);
            assert!(original[0].2.unwrap().y > 0.);
            assert!(original[0].3 > 0. && original[0].3 < 1.);
            assert_eq!(original, rows(&pressed));
            shell.cancel_presses();
        }
    }

    #[test]
    fn android_floating_drawer_clips_and_picks_the_same_rows() {
        if !config::android_test() {
            return;
        }
        let mut d = (*config::design()).clone();
        d.launcher.fullscreen = false;
        config::install_design(d);
        let spec = ThemeSpec::default();
        let mut s = Shell::new_pending_icons(apps(), spec);
        let mut fonts = Fonts::load().unwrap();
        s.set_reduce_motion(true);
        s.launcher_open = true;
        s.set_launcher_open(true);
        for (w, h) in [(1920., 1080.), (720., 420.), (320., 640.)] {
            let card = launcher_card(w, h);
            assert!(card.bottom() <= s.navigation_area(w, h).y);
            let edge = (f64::from(card.x + 1.), f64::from(card.y + 1.)).into();
            assert_eq!(s.launcher_hit(w, h, edge), LauncherHit::Scrim);
            for query in ["", "test"] {
                s.clear_launcher_query();
                for c in query.chars() {
                    s.launcher_push(c);
                }
                let layout = s.result_layout(w, h);
                let last = s.search_results().len() - 1;
                s.select_result(w, h, isize::MAX);
                let row = layout.rect(last, s.launcher_scroll());
                assert!(
                    row.y >= layout.viewport.y - 0.01
                        && row.bottom() <= layout.viewport.bottom() + 0.01,
                    "{w}x{h}"
                );
                assert!(layout.viewport.bottom() <= card.bottom());
                let point = (f64::from(row.x + row.w / 2.), f64::from(row.y + row.h / 2.)).into();
                assert_eq!(s.launcher_hit(w, h, point), LauncherHit::Tile(last));
                let placement = s.launcher_placement(w, h, 0.8);
                let frame = s.render_launcher(&spec.light(), &mut fonts, w, h, 0.8, None);
                assert!(frame.pieces.iter().skip(1).all(|(layer, _)| layer
                    .rounded
                    .is_some_and(|clip| clip.rect == placement.target)));
                let field = placement.map_rect(search_rect(w, h));
                let text = &frame.pieces[3].0;
                assert!(
                    (text.loc.x - f64::from(field.x)).abs() < 0.01
                        && (text.loc.y - f64::from(field.y)).abs() < 0.01
                );
                let center = (
                    f64::from(field.x + field.w / 2.),
                    f64::from(field.y + field.h / 2.),
                )
                    .into();
                assert_eq!(
                    s.launcher_hit(w, h, placement.unmap(center)),
                    LauncherHit::Input
                );
            }
        }
    }
}
