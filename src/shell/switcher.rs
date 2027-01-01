//! One horizontal row of recent windows. Only the visible cards need titles,
//! artwork or client textures. Input and painting share this layout.
use super::*;

pub(crate) struct SwitchItem {
    pub meta: WindowMeta,
    pub minimized: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SwitchLayout {
    pub panel: RectF,
    pub selected: usize,
    pub total: usize,
    start: usize,
    count: usize,
    width: f32,
    inset: f32,
    header: f32,
}

impl SwitchLayout {
    pub fn new(size: Size<i32, Logical>, total: usize, selected: usize) -> Self {
        debug_assert!(total > 0 && selected < total);
        let (w, h) = (size.w.max(1) as f32, size.h.max(1) as f32);
        let gap = 10.;
        let outer = if w >= 560. { 32. } else { 6. };
        let available = (w - 2. * outer).max(1.);
        let inset = 16f32.min((available / 10.).floor()).min((h / 10.).floor());
        let room = available - 2. * inset;
        let count = (((room + gap) / (180. + gap)).floor() as usize)
            .clamp(1, 5)
            .min(total);
        let start = selected.saturating_sub(count / 2).min(total - count);
        let width = ((room + gap) / count as f32 - gap).floor().clamp(1., 244.);
        let header = if h >= 144. && width >= 140. {
            58.
        } else {
            inset
        };
        let panel_width = width * count as f32 + 2. * inset + gap * (count - 1) as f32;
        let height = (header + inset + 62. + (width - 16.) * 0.5625)
            .ceil()
            .min((h - 2. * inset).max(1.));
        Self {
            panel: RectF {
                x: ((w - panel_width) * 0.5).floor(),
                y: ((h - height) * 0.5).floor(),
                w: panel_width,
                h: height,
            },
            selected,
            total,
            start,
            count,
            width,
            inset,
            header,
        }
    }

    pub fn visible(self) -> std::ops::Range<usize> {
        self.start..self.start + self.count
    }

    pub fn card(self, index: usize) -> RectF {
        debug_assert!(self.visible().contains(&index));
        RectF {
            x: self.panel.x + self.inset + (index - self.start) as f32 * (self.width + 10.),
            y: self.panel.y + self.header,
            w: self.width,
            h: (self.panel.h - self.header - self.inset).max(1.),
        }
    }

    pub fn preview(self, index: usize) -> Option<RectF> {
        let r = self.card(index);
        (r.w >= 108. && r.h >= 96.).then_some(RectF {
            x: r.x + 8.,
            y: r.y + 8.,
            w: r.w - 16.,
            h: r.h - 62.,
        })
    }

    pub fn fit(width: i32, height: i32, area: RectF) -> WindowPose {
        let source = RectF {
            x: 0.,
            y: 0.,
            w: width.max(1) as f32,
            h: height.max(1) as f32,
        };
        let scale = (area.w / source.w).min(area.h / source.h).min(1.);
        let (w, h) = (source.w * scale, source.h * scale);
        WindowPose {
            source,
            clip: None,
            target: RectF {
                x: (area.x + (area.w - w) / 2.).round(),
                y: (area.y + (area.h - h) / 2.).round(),
                w,
                h,
            },
            alpha: 1.,
        }
    }

    pub fn hit(self, pos: Point<f64, Logical>) -> Option<usize> {
        self.visible()
            .find(|&index| self.card(index).contains_rounded(pos, 22.))
    }

    pub fn key(self, theme: &Theme, items: &[SwitchItem], hover: Option<usize>) -> u64 {
        let mut hash = KeyHash::new()
            .u64(theme.cache_key())
            .f32(self.panel.w)
            .f32(self.panel.h)
            .f32(self.header)
            .f32(self.inset)
            .u64(self.total as u64)
            .u64(self.selected as u64)
            .u64(hover.unwrap_or(usize::MAX) as u64);
        for item in items {
            for field in [&item.meta.app_id, &item.meta.title] {
                hash = hash.u64(field.len() as u64).str(field);
            }
            hash = hash.bool(item.minimized);
        }
        hash.finish()
    }
}

impl Shell {
    pub(crate) fn paint_switcher(
        &self,
        fonts: &mut Fonts,
        theme: &Theme,
        layout: SwitchLayout,
        items: &[SwitchItem],
        hover: Option<usize>,
    ) -> Surface {
        let panel = layout.panel;
        let mut s = Surface::new(panel.w as u32, panel.h as u32);
        s.fill_round_rect(0., 0., panel.w, panel.h, 34., theme.surface_container_high);
        if layout.header > layout.inset {
            let item = &items[layout.selected - layout.start];
            let title = if item.meta.title.trim().is_empty() {
                &item.meta.app_id
            } else {
                &item.meta.title
            };
            let counter = format!("{} / {}", layout.selected + 1, layout.total);
            let label = material::label();
            let counter_width = fonts.text_width_styled(label, &counter).ceil() + 24.;
            let right = panel.w - 20. - counter_width;
            let style = material::title();
            let text = fit_text(fonts, style, title, right - 44.);
            fonts.draw_text_role(
                &mut s,
                26.,
                30. - style.line_height / 2.,
                style,
                &text,
                theme.on_surface,
            );
            s.fill_round_rect(
                right,
                16.,
                counter_width,
                28.,
                14.,
                theme.secondary_container,
            );
            fonts.draw_text_centered(
                &mut s,
                (right + counter_width / 2., 30.),
                label,
                &counter,
                theme.on_secondary_container,
            );
        }
        for (index, item) in layout.visible().zip(items) {
            let r = layout.card(index);
            let x = r.x - panel.x;
            let y = r.y - panel.y;
            let active = index == layout.selected;
            let preview = layout.preview(index);
            let (bg, fg) = if active {
                (theme.primary_container, theme.on_primary_container)
            } else if hover == Some(index) {
                (theme.surface_container_highest, theme.on_surface)
            } else {
                (theme.surface_container_low, theme.on_surface_variant)
            };
            s.fill_round_rect(x, y, r.w, r.h, 22., bg);
            if active && r.w >= 12. && r.h >= 12. {
                s.stroke_round_rect(
                    x + 1.5,
                    y + 1.5,
                    r.w - 3.,
                    r.h - 3.,
                    20.5,
                    3.,
                    theme.primary,
                );
            }
            let cy = if let Some(area) = preview {
                s.fill_round_rect(
                    area.x - panel.x,
                    area.y - panel.y,
                    area.w,
                    area.h,
                    15.,
                    theme.surface_container,
                );
                y + r.h - 28.
            } else {
                y + r.h / 2.
            };
            if r.h < 24. || r.w < 36. {
                continue;
            }
            let icon = self.window_icon(&item.meta);
            let cx = x + 28f32.min(r.w / 2.);
            if !icon.paint(&mut s, (cx, cy), 28.) {
                s.circle(
                    cx,
                    cy,
                    16.,
                    if active {
                        theme.primary
                    } else {
                        theme.secondary_container
                    },
                );
                fonts.draw_icon_centered(
                    &mut s,
                    cx,
                    cy,
                    config::icon_for_key(icon.key),
                    20.,
                    if active {
                        theme.on_primary
                    } else {
                        theme.on_secondary_container
                    },
                );
            }
            let minimized = item.minimized && r.w >= 120.;
            let app_name = self.window_app(&item.meta.app_id).map(|app| &app.name);
            let caption = match (preview, app_name) {
                (Some(_), Some(name)) => name,
                _ if item.meta.title.is_empty() => &item.meta.app_id,
                _ => &item.meta.title,
            };
            let style = material::body();
            let label = fit_text(
                fonts,
                style,
                caption,
                r.w - if minimized { 94. } else { 70. },
            );
            fonts.draw_text_role(
                &mut s,
                x + 52.,
                cy - style.line_height / 2.,
                style,
                &label,
                fg,
            );
            if minimized {
                fonts.draw_icon_centered(&mut s, x + r.w - 23., cy, "minimize", 20., fg);
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switcher_never_stretches_or_enlarges_a_client() {
        let preview = RectF {
            x: 53.,
            y: 17.,
            w: 228.,
            h: 129.,
        };
        for (w, h) in [(900, 540), (1920, 1080), (480, 950), (35, 61), (3840, 600)] {
            let pose = SwitchLayout::fit(w, h, preview);
            let area = pose.target;
            assert!(area.w <= w as f32 && area.h <= h as f32);
            assert!(area.x >= preview.x && area.y >= preview.y);
            assert!(
                area.right() <= preview.right() + 0.5 && area.bottom() <= preview.bottom() + 0.5
            );
            assert!((area.w / w as f32 - area.h / h as f32).abs() < 0.0001);
        }
    }
    #[test]
    fn switcher_keeps_the_selected_card_visible_and_clickable_after_reflow() {
        for size in [
            (125, 68),
            (320, 220),
            (800, 480),
            (1920, 1080),
            (3840, 2160),
        ] {
            for total in [1, 2, 3, 7, 30, 120] {
                for selected in 0..total {
                    let layout = SwitchLayout::new(size.into(), total, selected);
                    assert!(layout.visible().contains(&selected));
                    assert!(layout.visible().len() <= 5);
                    assert!(layout.panel.x >= 0. && layout.panel.y >= 0.);
                    assert!(
                        layout.panel.right() <= size.0 as f32
                            && layout.panel.bottom() <= size.1 as f32
                    );
                    for i in layout.visible() {
                        let c = layout.card(i);
                        let center = (f64::from(c.x + c.w / 2.), f64::from(c.y + c.h / 2.)).into();
                        assert_eq!(layout.hit(center), Some(i));
                        assert_eq!(layout.hit((f64::from(c.x), f64::from(c.y)).into()), None);
                        if let Some(p) = layout.preview(i) {
                            assert!(
                                p.x > c.x
                                    && p.y > c.y
                                    && p.right() < c.right()
                                    && p.bottom() < c.bottom()
                            );
                        }
                    }
                }
            }
        }
    }
}
