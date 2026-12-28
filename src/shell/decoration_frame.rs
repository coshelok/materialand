//! Split a server frame into a titlebar and three exterior strips. No client
//! pixel, including a transparent terminal background, has a backing texture.
use super::*;

pub(super) type Strip = Rectangle<i32, Logical>;

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub header: Strip,
    pub edges: [Strip; 3],
    pub padding: f32,
    radius: f32,
    size: (f32, f32),
}

impl Frame {
    /// Coordinates are relative to the frame's top left. The four strips touch
    /// but never overlap, so opacity stays uniform throughout window motion.
    pub fn new(layout: &DecorLayout, flush: bool) -> Option<Self> {
        let design = config::design();
        let pad = if flush {
            0
        } else {
            design.shadow.padding.ceil() as i32
        };
        let border = design.window.border as i32;
        let edge = pad + border;
        let title = layout.titlebar.h as i32;
        let w = layout.content.w as i32;
        let h = layout.content.h as i32;
        // Don't attempt an unbounded allocation for an invalid geometry. The
        // client tree still draws even if the chrome cannot be represented.
        if !(1..=16_384).contains(&w) || !(1..=16_384).contains(&h) {
            return None;
        }
        let width = w + edge * 2;
        let top = title + pad;
        let pixels = i64::from(width) * i64::from(top + edge) + 2 * i64::from(edge) * i64::from(h);
        if pixels > 4 * 1024 * 1024 {
            return None;
        }
        let strip = |x, y, w, h| Rectangle::new((x, y).into(), (w, h).into());
        Some(Self {
            header: strip(-pad, -pad, width, top),
            edges: [
                strip(-pad, title, edge, h),
                strip(border + w, title, edge, h),
                strip(-pad, title + h, width, edge),
            ],
            padding: pad as f32,
            radius: if flush {
                0.
            } else {
                design.shape.extra_large.min(layout.titlebar.h)
            },
            size: (layout.frame.w, layout.frame.h),
        })
    }

    fn backdrop(&self, strip: Strip, theme: &Theme) -> Surface {
        let mut surface = Surface::new(strip.size.w as u32, strip.size.h as u32);
        let x = -strip.loc.x as f32;
        let y = -strip.loc.y as f32;
        if self.padding > 0. {
            surface.shadow_round_rect(
                x,
                y,
                self.size.0,
                self.size.1,
                self.radius,
                config::design().shadow.spread,
                theme.shadow,
            );
        }
        surface
    }

    pub fn titlebar(&self, theme: &Theme, focused: bool) -> Surface {
        let mut surface = self.backdrop(self.header, theme);
        let design = config::design();
        let fill = Theme::mix(
            theme.surface_for_elevation(1),
            theme.secondary_container,
            if focused {
                design.window.focused_tint
            } else {
                design.window.inactive_tint
            },
        );
        // The surface ends exactly at the client's top edge. Drawing the full
        // path into it clips the lower corners without a full-window mask.
        surface.fill_round_rect(
            self.padding,
            self.padding,
            self.size.0,
            self.size.1,
            self.radius,
            fill,
        );
        surface
    }

    pub fn shadows(&self, theme: &Theme) -> Vec<(MemoryRenderBuffer, Point<i32, Logical>)> {
        self.edges
            .iter()
            .filter(|s| self.padding > 0. && s.size.w > 0 && s.size.h > 0)
            .map(|&strip| (self.backdrop(strip, theme).to_memory_buffer(), strip.loc))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_client_has_no_system_backdrop_or_light_outline() {
        let layout = decor_layout(Rectangle::new((100, 100).into(), (320, 240).into()));
        let frame = Frame::new(&layout, false).unwrap();
        let client = Rectangle::new((1, 44).into(), (320, 240).into());
        let mut parts = vec![frame.header];
        parts.extend(frame.edges);
        for (i, part) in parts.iter().enumerate() {
            assert!(part.intersection(client).is_none());
            assert!(parts[..i]
                .iter()
                .all(|other| other.intersection(*part).is_none()));
        }
        let area = |r: &Strip| r.size.w * r.size.h;
        assert_eq!(
            parts.iter().map(area).sum::<i32>() + area(&client),
            frame.header.size.w * (frame.header.size.h + 240 + frame.edges[2].size.h)
        );
        for theme in [ThemeSpec::default().light(), ThemeSpec::default().dark()] {
            for focused in [false, true] {
                let header = frame.titlebar(&theme, focused);
                let center = header.width() / 2;
                let bottom = header.pixmap.height() - 1;
                assert_eq!(header.pixmap.pixel(center, bottom).unwrap().alpha(), 255);
                assert!(header.pixmap.pixel(0, 0).unwrap().alpha() < 5);
                for edge in frame.edges {
                    let shadow = frame.backdrop(edge, &theme);
                    assert!(shadow.pixmap.pixels().iter().any(|p| p.alpha() > 0));
                    assert!(shadow
                        .pixmap
                        .pixels()
                        .iter()
                        .all(|p| { (p.red(), p.green(), p.blue()) == (0, 0, 0) }));
                }
            }
        }
    }

    #[test]
    fn flush_frames_have_square_titles_and_no_shadow_between_panes() {
        let layout = decor_layout(Rectangle::new((1, 44).into(), (1918, 979).into()));
        let frame = Frame::new(&layout, true).unwrap();
        let theme = ThemeSpec::default().light();
        let header = frame.titlebar(&theme, true);
        assert!(frame.shadows(&theme).is_empty());
        assert_eq!((header.width(), header.pixmap.height()), (1920, 44));
        assert_eq!(header.pixmap.pixel(0, 0).unwrap().alpha(), 255);
        assert_eq!(header.pixmap.pixel(1919, 43).unwrap().alpha(), 255);
        let invalid = decor_layout(Rectangle::new((0, 0).into(), (i32::MAX, 1).into()));
        assert!(Frame::new(&invalid, false).is_none());
    }

    #[test]
    fn decoration_raster_cost_tracks_perimeter() {
        let theme = ThemeSpec::default().light();
        for (w, h) in [(900, 540), (1918, 979), (3838, 2059)] {
            let layout = decor_layout(Rectangle::new((100, 100).into(), (w, h).into()));
            let frame = Frame::new(&layout, false).unwrap();
            let top = frame.header.size;
            let title_pixels = top.w * top.h;
            let total = title_pixels + frame.edges.iter().map(|r| r.size.w * r.size.h).sum::<i32>();
            let old = total + w * h;
            assert!(total * 5 < old);
            assert!(title_pixels * 9 < old);
            if std::env::var_os("MATERIALAND_MEASURE_DECOR").is_some() {
                let mut times = Vec::new();
                for _ in 0..7 {
                    let start = std::time::Instant::now();
                    let header = frame.titlebar(&theme, true);
                    std::hint::black_box(header.to_memory_buffer());
                    times.push(start.elapsed());
                }
                times.sort();
                println!("{w}x{h} frame+copy {:?}, {title_pixels} pixels per title refresh, {total} cold, {old} before", times[3]);
                let spec = ThemeSpec::default();
                let shell = Shell::new(vec![], spec);
                let mut fonts = Fonts::load().unwrap();
                let base = frame.titlebar(&theme, true);
                let mut warm = Vec::new();
                for count in 0..21 {
                    let meta = WindowMeta {
                        title: format!("Терминал — compiling materialand ({count}/21)"),
                        app_id: "terminal".into(),
                    };
                    let start = std::time::Instant::now();
                    let painted = shell.paint_titlebar(
                        &theme,
                        &mut fonts,
                        &layout,
                        &base,
                        DecorParams {
                            meta: &meta,
                            focused: true,
                            maximized: false,
                            split: false,
                        },
                        [(false, false); 3],
                    );
                    std::hint::black_box(painted.to_memory_buffer());
                    warm.push(start.elapsed());
                }
                warm.sort();
                println!(
                    "{w}x{h} cached backdrop + label + controls + copy {:?}",
                    warm[10]
                );
            }
        }
    }
}
