//! All apps. The background stretches a single opaque pixel, the typing
//! surface is only the field and tabs. App textures remain independently
//! scrollable. The alphabet is computed once for each catalog snapshot.
use super::*;

#[derive(Default)]
pub(in crate::shell) struct Drawer {
    background: LayerCache,
    header: LayerCache,
    message: LayerCache,
    alphabet: std::cell::OnceCell<Vec<(char, usize)>>,
    rail: LayerCache,
}

pub(in crate::shell) fn drawer_buttons(
    w: f32,
    h: f32,
) -> impl Iterator<Item = (LauncherHit, RectF)> {
    let field = search_rect(w, h);
    [
        (LauncherHit::Dismiss, field.x - 42.),
        (LauncherHit::Settings, field.right() + 42.),
    ]
    .into_iter()
    .filter(move |_| w >= 540.)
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
    fn alphabet(&self) -> &[(char, usize)] {
        self.drawer.alphabet.get_or_init(|| {
            let mut letters = Vec::new();
            for (slot, app) in self.apps.iter().enumerate() {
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

    pub(in crate::shell) fn alphabet_rect(&self, w: f32, h: f32) -> Option<RectF> {
        if !android_mode() || !self.grid_visible() || w < 560. {
            return None;
        }
        let view = launcher_viewport(w, h);
        let count = self.alphabet().len();
        if count < 2 || view.h < 120. {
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
        let scroll =
            (layout.rect(slot, 0.).y - layout.viewport.y).min(layout.scroll_max(self.apps.len()));
        // Keep the highlighted letter under the pointer; no catch-up on release.
        self.launcher_scroll_target = scroll;
        self.launcher_scroll.snap(scroll);
    }

    fn paint_alphabet(&mut self, fonts: &mut Fonts, t: &Theme, r: RectF, w: f32, h: f32) {
        let layout = self.result_layout(w, h);
        let selected = self
            .launcher_selection
            .unwrap_or_else(|| layout.first_visible(self.launcher_scroll(), self.apps.len()));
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
            let skip = (19. / step).ceil() as usize;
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
                    material::label(),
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
                material::label(),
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
        card: RectF,
        anim: RectF,
        key: u64,
    ) {
        let (w, h) = (card.w, card.bottom());
        let delta = anim.y - card.y;
        let moved = |r: RectF| RectF {
            y: r.y + delta,
            ..r
        };
        let bg = t.cache_key();
        if !self.drawer.background.select(bg) {
            let mut s = Surface::new(1, 1);
            s.clear(t.surface_container_low);
            store(&mut self.drawer.background, bg, s);
        }
        // Keep the bottom covered when the spatial spring overshoots.
        let bounds = RectF {
            h: anim.h + (-delta).max(0.),
            ..anim
        };
        let (mut sheet, alpha) = piece(&self.drawer.background, bounds);
        // Only the leading corners are visible. Flatten the sheet into the
        // status bar as it settles, including a reversed pull from the top.
        if delta > 0.5 {
            sheet.rounded = Some(RoundedClip {
                rect: bounds,
                radius: (delta * 0.42).min(56.),
            });
        }
        pieces.push((sheet, alpha));
        let field = search_rect(w, h);
        let left = (field.x - 82.).max(0.);
        let view = self.result_layout(w, h).viewport;
        let toolbar = RectF {
            x: left,
            y: card.y,
            w: w - 2. * left,
            h: (view.y - card.y).max(1.),
        };
        if !self.drawer.header.select(key) {
            let mut s = Surface::new(toolbar.w.ceil() as u32, toolbar.h.ceil() as u32);
            self.paint_search_header(&mut s, fonts, t, (w, h), (toolbar.x, toolbar.y));
            store(&mut self.drawer.header, key, s);
        }
        let visible = (1. - delta / card.h).clamp(0., 1.);
        let (header, _) = piece(&self.drawer.header, moved(toolbar));
        pieces.push((header, crate::motion::smooth_opacity(visible * 3.2)));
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
            pieces.push(piece(&self.drawer.rail, moved(rail)));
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
        for c in "testz".chars() {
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
            assert!(s.search_rows.len() < 15);
        }
        assert!(s.drawer.message.as_ref().is_some());
        s.clear_launcher_query();
        render(&mut s, &mut fonts);
        assert_eq!(icon(&s), initial);
    }
}
