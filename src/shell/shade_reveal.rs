//! Expansion-driven content phases: reversible while dragging, with no timers.
use super::*;

#[derive(Clone, Copy)]
struct Band {
    y: f32,
    end: f32,
    delay: f32,
}
impl Band {
    fn offset(self, progress: f32) -> f32 {
        if self.y == 0.0 {
            return 0.0;
        }
        // Spatial progress retains the parent spring's small landing rebound;
        // alpha uses a separate monotone curve. Dragging and reversal need no timer.
        let spatial = ((progress - self.delay) / (1.0 - self.delay)).clamp(0.0, 1.08);
        let travel = 16.0 + self.delay * 56.0;
        (spatial - 1.0) * travel
    }
}
fn phase(progress: f32, delay: f32) -> f32 {
    // Keep exposed content legible when the edge is held partway down.
    // The delay still orders the rows, but the clock is already opaque
    // when the first row of tiles starts to appear.
    let span = if android_mode() {
        (0.19 + delay * 0.58).min(1.0 - delay)
    } else {
        0.94 - delay
    };
    crate::motion::smooth_opacity((progress - delay) / span)
}
impl Shell {
    fn reveal_bands(&self, w: f32, h: f32, column: bool) -> Vec<Band> {
        self.bands_for_page(w, h, column, self.appearance_page, self.shade_scroll)
    }

    fn bands_for_page(&self, w: f32, h: f32, column: bool, style: bool, scroll: f32) -> Vec<Band> {
        let d = config::design();
        let rect = quick_settings_rect(w, h);
        let notifications = column || (self.notifications_open && !shade_split(w));
        let main = !notifications && self.connection_page.is_none() && !style;
        let header = if notifications {
            notification_top(w)
        } else if self.connection_page.is_some() {
            connection_content_top() + 48.0
        } else if style {
            palette_top(rect.w)
        } else {
            controls_header(rect, false)
        }
        .min(rect.h);
        let mut bands = Vec::new();
        if main && !column && header >= quick_tiles_top() {
            let brightness = (d.shade.brightness_y - 16.0).clamp(0.0, header);
            bands.push(Band {
                y: 0.0,
                end: brightness,
                delay: 0.0,
            });
            bands.push(Band {
                y: brightness,
                end: header,
                delay: 0.08,
            });
        } else {
            bands.push(Band {
                y: 0.0,
                end: header,
                delay: if column { 0.12 } else { 0.0 },
            });
        }
        if notifications {
            let scroll = if column {
                self.notice_scroll.value()
            } else {
                scroll
            };
            let footer = (rect.h - super::notifications::notification_footer_height()).max(header);
            let delay = if column { 0.26 } else { 0.16 };
            let mut y = header - scroll;
            let heights = std::iter::once(self.media_height()).chain(
                self.notifications
                    .items
                    .iter()
                    .rev()
                    .map(super::notifications::stride),
            );
            for height in heights {
                if y >= footer {
                    break;
                }
                let start = y.max(header);
                y += height;
                let end = y.min(footer);
                if end > start {
                    bands.push(Band {
                        y: start,
                        end,
                        delay: (delay + (bands.len() - 1) as f32 * 0.07).min(0.55),
                    });
                }
            }
            if y < footer {
                bands.push(Band {
                    y: y.max(header),
                    end: footer,
                    delay,
                });
            }
            bands.push(Band {
                y: footer,
                end: rect.h,
                delay: 0.4,
            });
            return bands;
        }
        if main && android_mode() {
            // Keep each pair of switches and each row of tools intact, even
            // when sliders and controls scroll together on a short screen.
            let mut start = header;
            let gap = d.quick_settings.tile_gap.min(rect.w * 0.08);
            let mut row = 0;
            let mut last_top = -1.;
            for tile in android_tile_slots(rect)
                .into_iter()
                .take(d.android.tiles.len() + 1)
            {
                if tile.y == last_top {
                    continue;
                }
                last_top = tile.y;
                let top = (tile.y - rect.y - scroll - gap / 2.).clamp(header, rect.h);
                if top > start {
                    bands.push(Band {
                        y: start,
                        end: top,
                        delay: (0.09 + 0.075 * row as f32).min(0.52),
                    });
                    start = top;
                    row += 1;
                }
            }
            if start < rect.h {
                bands.push(Band {
                    y: start,
                    end: rect.h,
                    delay: (0.09 + 0.075 * row as f32).min(0.52),
                });
            }
            return bands;
        }
        let stride = if self.connection_page.is_some() {
            d.power.row_height
        } else if style {
            d.quick_settings.chip_height + d.quick_settings.chip_gap
        } else {
            shade_style_button(rect).h + d.quick_settings.tile_gap
        }
        .max(1.0);
        let scroll = if column {
            self.notice_scroll.value()
        } else {
            scroll
        }
        .max(0.0);
        let mut y = header;
        let mut row = 0;
        while y < rect.h {
            let end = (y + stride - if row == 0 { scroll % stride } else { 0.0 }).min(rect.h);
            bands.push(Band {
                y,
                end,
                delay: (if column { 0.26 } else { 0.16 } + row as f32 * 0.07).min(0.55),
            });
            y = end;
            row += 1;
        }
        bands
    }

    fn visible_contour(&self, w: f32, h: f32, progress: f32, right: bool) -> RectF {
        let mut contour = shade_contour(w, h, progress, right);
        if !right
            && android_mode()
            && !self.appearance_page
            && !self.editing_tiles()
            && self.connection_page.is_none()
            && (!self.notifications_open || shade_split(w))
            && self.style_motion.settled()
        {
            // Both columns still track the same pull. Stop revealing the
            // controls when the last row becomes fully visible.
            let panel = quick_settings_rect(w, h);
            let face = controls_face(panel);
            if face.h < panel.h {
                contour.h = contour.h.min(face.h);
            }
        }
        contour
    }

    pub fn shade_visible_contains(&self, w: f32, h: f32, point: Point<f64, Logical>) -> bool {
        if shade_reveals() {
            [false, true]
                .into_iter()
                .filter(|right| !right || shade_split(w))
                .any(|right| {
                    self.visible_contour(w, h, self.quick_settings_progress(), right)
                        .contains_rounded(point, sheet_radius())
                })
        } else {
            shade_contains(
                w,
                h,
                self.quick_settings_placement(w, h, self.quick_settings_progress())
                    .unmap(point),
            )
        }
    }
    pub fn shade_content_visible(&self, w: f32, h: f32, point: Point<f64, Logical>) -> bool {
        self.shade_content_point(w, h, point).is_some()
    }

    /// Undo each native-size row's presentation translation for pointer input.
    pub fn shade_content_point(
        &self,
        w: f32,
        h: f32,
        point: Point<f64, Logical>,
    ) -> Option<Point<f64, Logical>> {
        if !self.shade_visible_contains(w, h, point) {
            return None;
        }
        if !shade_reveals() {
            return Some(
                self.quick_settings_placement(w, h, self.quick_settings_progress())
                    .unmap(point),
            );
        }
        let column = shade_split(w) && point.x >= f64::from(notification_panel(w, h).x);
        if !column && !self.style_accepts_point(w, h, point) {
            return None;
        }
        let y = point.y as f32 - quick_settings_rect(w, h).y;
        let progress = self.quick_settings_progress();
        self.reveal_bands(w, h, column)
            .into_iter()
            .rev()
            .find_map(|band| {
                let offset = band.offset(progress);
                (y - offset >= band.y
                    && y - offset < band.end
                    && phase(progress, band.delay) >= 0.1)
                    .then_some((point.x, point.y - f64::from(offset)).into())
            })
    }

    pub(super) fn reveal_shade_frame(
        &mut self,
        frame: &mut OverlayFrame,
        theme: &Theme,
        w: f32,
        h: f32,
        progress: f32,
    ) {
        // Settled frames keep the original header/body crops and draw count.
        if progress == 1.0 && self.notice_drag.is_none() {
            return;
        }
        if !self.shade_surface.select(theme.cache_key()) {
            let mut surface = Surface::new(1, 1);
            surface.clear(theme.surface_container_low);
            let buffer = surface.to_memory_buffer();
            self.shade_surface.store(CachedLayer {
                key: theme.cache_key(),
                surface,
                buffer,
            });
        }
        // Swipe offsets live inside the shade transform. Apply them even if
        // the panel spring is still landing or the pointer changes direction.
        self.slide_notice(frame, w, h, theme.cache_key());
        if progress == 1.0 {
            return;
        }
        let mut pieces = std::mem::take(&mut frame.pieces).into_iter();
        if let Some(scrim) = pieces.next() {
            frame.pieces.push(scrim);
        }
        let rect = quick_settings_rect(w, h);
        let mut painted = [false; 2];
        // Each page keeps its own row boundaries even if the user
        // changes direction while the parent shade is still moving.
        let transition = self.style_reveal(w, h);
        let left_bands = if let Some(reveal) = &transition {
            self.bands_for_page(w, h, false, false, reveal.root_scroll)
        } else {
            self.reveal_bands(w, h, false)
        };
        let style_bands =
            transition.map(|reveal| self.bands_for_page(w, h, false, true, reveal.style_scroll));
        let right_bands = shade_split(w).then(|| self.reveal_bands(w, h, true));
        // The second column starts with its fixed header. A swiped card
        // below it may be crossing into the first column.
        let mut column = false;
        for (layer, opacity) in pieces {
            column |= shade_split(w) && layer.loc.x >= f64::from(notification_panel(w, h).x);
            let contour = self.visible_contour(w, h, progress, column);
            let clip = Some(RoundedClip {
                rect: contour,
                radius: sheet_radius(),
            });
            if (android_mode() || !shade_split(w)) && !column && !painted[usize::from(column)] {
                frame.pieces.push((
                    LayerFrame {
                        rounded: clip,
                        source: None,
                        buffer: self.shade_surface.as_ref().unwrap().buffer.clone(),
                        loc: (f64::from(contour.x), f64::from(contour.y)).into(),
                        size: Some(
                            (contour.w.round() as i32, contour.h.ceil().max(1.0) as i32).into(),
                        ),
                    },
                    crate::motion::smooth_opacity(progress * if android_mode() { 9. } else { 3. }),
                ));
                painted[usize::from(column)] = true;
            }
            // The common contour above already fills the background under
            // translated cards. Only textured crops need band transforms.
            let Some(source) = layer.source else {
                // The editor already positions each whole tile. If the
                // pencil was tapped during the opening spring, intersect
                // both masks without re-slicing tiles into slider bands.
                if !column && self.editing_tiles() {
                    if let Some(inner) = layer
                        .rounded
                        .and_then(|clip| style_motion::visible_clip(clip, contour))
                    {
                        frame.pieces.push((
                            LayerFrame {
                                rounded: Some(inner),
                                ..layer
                            },
                            opacity,
                        ));
                    }
                }
                continue;
            };
            // The Style reveal can still be active while the shade itself
            // is expanding or being dismissed. Retain the inner contour and
            // bound it by the visible portion of the parent sheet.
            let (clip, bands) = if column {
                // The floating message stack moves by whole cards. A shared
                // contour would cut through text as the left sheet unfolds.
                let clip = if android_mode() { None } else { clip };
                (clip, right_bands.as_ref().unwrap())
            } else if let Some((inner, bands)) = layer
                .rounded
                .filter(|inner| inner.rect != rect)
                .zip(style_bands.as_ref())
            {
                let Some(inner) = style_motion::visible_clip(inner, contour) else {
                    continue;
                };
                (Some(inner), bands)
            } else {
                (clip, &left_bands)
            };
            let top = layer.loc.y as f32;
            for band in bands {
                let start = top.max(rect.y + band.y);
                let end = (top + source.h).min(rect.y + band.end);
                let alpha = if column && self.empty_notice_column() {
                    opacity * phase(progress, band.delay.max(0.39))
                } else {
                    opacity * phase(progress, band.delay)
                };
                if end <= start || alpha <= 0.001 {
                    continue;
                }
                frame.pieces.push((
                    LayerFrame {
                        rounded: clip,
                        buffer: layer.buffer.clone(),
                        source: Some(RectF {
                            y: source.y + start - top,
                            h: end - start,
                            ..source
                        }),
                        loc: (layer.loc.x, f64::from(start + band.offset(progress))).into(),
                        size: Some(
                            (
                                source.w.round() as i32,
                                (end - start).round().max(1.0) as i32,
                            )
                                .into(),
                        ),
                    },
                    alpha,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_reveal_moves_each_complete_card_in_one_band() {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        shell.appearance_page = true;
        let (w, h) = (1920.0, 1080.0);
        let rect = quick_settings_rect(w, h);
        let bands = shell.reveal_bands(w, h, false);
        for index in 0..9 {
            let card = palette_chip_rect_in(rect, index);
            let top = card.y - rect.y;
            let bottom = top + card.h;
            assert!(
                bands.iter().any(|band| band.y <= top && band.end >= bottom),
                "palette {index} is split between independently moving bands"
            );
        }
    }

    #[test]
    fn expansion_reveals_top_first_with_ordered_opacity_and_cached_native_content() {
        let mut fonts = Fonts::load().unwrap();
        for (w, h) in [(1920.0, 1080.0)] {
            let mut shell = Shell::new(vec![], ThemeSpec::default());
            shell.set_quick_settings_open(true);
            let theme = ThemeSpec::default().light();
            let mut cached = None;
            for p in [0.2, 0.55, 0.8, 0.35, 1.0, 1.03] {
                shell.drag_shade(p);
                let frame = shell.render_quick_settings(
                    &theme,
                    &mut fonts,
                    w,
                    h,
                    p,
                    0.5,
                    ColorVariant::Neutral,
                    None,
                );
                let texture = shell
                    .qs_layer
                    .as_ref()
                    .unwrap()
                    .surface
                    .pixmap
                    .data()
                    .as_ptr();
                if let Some(previous) = cached {
                    assert_eq!(texture, previous, "drag must reuse the raster");
                }
                cached = Some(texture);
                let rect = quick_settings_rect(w, h);
                if p >= 0.55 {
                    let tile = quick_setting_tile_rect(w, h, QuickAction::Wifi).unwrap();
                    let native = (tile.x + tile.w / 2.0, tile.y + tile.h / 2.0);
                    let pad = config::design().shadow.padding;
                    let texture_point = (native.0 - rect.x + pad, native.1 - rect.y + pad);
                    let painted = frame
                        .pieces
                        .iter()
                        .find_map(|(layer, alpha)| {
                            let source = layer.source?;
                            (layer.loc.x == f64::from(rect.x)
                                && *alpha >= 0.1
                                && source.contains(
                                    (f64::from(texture_point.0), f64::from(texture_point.1)).into(),
                                ))
                            .then_some(
                                (
                                    layer.loc.x + f64::from(texture_point.0 - source.x),
                                    layer.loc.y + f64::from(texture_point.1 - source.y),
                                )
                                    .into(),
                            )
                        })
                        .expect("visible Wi-Fi control must be rendered");
                    let unprojected = shell
                        .shade_content_point(w, h, painted)
                        .expect("painted control must accept input");
                    assert!((unprojected.y - f64::from(native.1)).abs() < 0.01);
                    assert_eq!(
                        quick_settings_hit(w, h, unprojected),
                        Some(QuickAction::Wifi)
                    );
                }
                let contour = shade_contour(w, h, p, false);
                assert_eq!(contour.y, rect.y, "the top must not slide off screen");
                if p < 1.0 {
                    assert!(contour.h < rect.h);
                }
                if p > 1.0 {
                    assert!(contour.h > rect.h && contour.h <= rect.h + 16.0);
                }
                let mut alphas = Vec::new();
                for (layer, alpha) in &frame.pieces {
                    if let Some(src) = layer.source {
                        let size = layer.size.unwrap();
                        assert!((size.w as f32 - src.w).abs() <= 1.0);
                        assert!((size.h as f32 - src.h).abs() <= 1.0, "do not stretch text");
                        if layer.loc.x == f64::from(rect.x) {
                            alphas.push(*alpha);
                        }
                    }
                }
                assert!(
                    alphas.windows(2).all(|a| a[0] >= a[1]),
                    "upper groups appear first"
                );
                if p == 0.55 {
                    assert!(alphas.len() >= 3 && alphas[0] > alphas[1] && alphas[1] > alphas[2]);
                    let hidden = (
                        f64::from(rect.x + rect.w / 2.0),
                        f64::from(contour.bottom() + 2.0),
                    )
                        .into();
                    assert!(!shell.shade_content_visible(w, h, hidden));
                    assert!(!shell.shade_visible_contains(w, h, hidden));
                    if shade_split(w) {
                        let right = notification_panel(w, h);
                        assert!(shell.shade_visible_contains(
                            w,
                            h,
                            (
                                f64::from(right.x + right.w / 2.0),
                                f64::from(right.y + 60.0)
                            )
                                .into()
                        ));
                    }
                }
            }
        }
    }
}
