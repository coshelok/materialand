//! Deterministic Full HD compositions. Only the application contents are
//! mock data. The shell uses its own frame strips, switcher, wallpaper and dock.
use super::*;
use crate::shell::decoration_frame::Frame;

const SIZE: (i32, i32) = (768, 432);
fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

pub(super) fn client(index: usize, fonts: &mut Fonts, t: &Theme) -> Surface {
    let mut s = Surface::new(SIZE.0 as u32, SIZE.1 as u32);
    let title = TextStyle::headline_small();
    let body = TextStyle::body_large();
    s.clear(t.surface);
    match index {
        0 => {
            s.fill_round_rect(0., 0., 192., 432., 0., t.surface_container);
            fonts.draw_text_role(&mut s, 24., 26., title, "Notebooks", t.on_surface);
            s.fill_round_rect(12., 80., 168., 48., 24., t.secondary_container);
            for (i, (icon, text)) in [
                ("landscape", "Travel"),
                ("home", "Home"),
                ("work", "Projects"),
                ("archive", "Archive"),
            ]
            .iter()
            .enumerate()
            {
                let y = 104. + 54. * i as f32;
                fonts.draw_icon_centered(&mut s, 38., y, icon, 22., t.on_surface_variant);
                fonts.draw_text_role(&mut s, 62., y - 12., body, text, t.on_surface);
            }
            fonts.draw_text_role(&mut s, 232., 34., title, "Alpine weekend", t.on_surface);
            fonts.draw_text_role(
                &mut s,
                232.,
                77.,
                body,
                "Saturday, 07:30   ·   Meet at the station",
                t.on_surface_variant,
            );
            s.fill_round_rect(232., 127., 490., 8., 4., t.surface_container_highest);
            s.fill_round_rect(232., 127., 245., 8., 4., t.primary);
            for (i, text) in [
                "Download the trail map",
                "Book the cabin",
                "Pack warm layers",
                "Charge the camera",
            ]
            .into_iter()
            .enumerate()
            {
                let y = 180. + 58. * i as f32;
                fonts.draw_icon_centered(
                    &mut s,
                    246.,
                    y,
                    if i < 2 {
                        "check_circle"
                    } else {
                        "radio_button_unchecked"
                    },
                    24.,
                    t.primary,
                );
                fonts.draw_text_role(&mut s, 276., y - 12., body, text, t.on_surface);
            }
        }
        1 => {
            s.vertical_gradient(0., 0., 768., 432., rgb(239, 135, 125), rgb(255, 230, 142));
            s.circle(499., 149., 80., rgb(255, 243, 193));
            for (color, points) in [
                (
                    rgb(199, 109, 119),
                    [177., 98., 185., 128., 204., 175., 98., 176., 129.],
                ),
                (
                    rgb(123, 85, 131),
                    [75., 158., 244., 205., 249., 269., 227., 152., 196.],
                ),
                (
                    rgb(71, 61, 109),
                    [181., 235., 256., 298., 282., 315., 294., 232., 154.],
                ),
                (
                    rgb(36, 38, 77),
                    [237., 255., 329., 349., 346., 379., 322., 287., 247.],
                ),
            ] {
                let mut path = PathBuilder::new();
                path.move_to(0., 432.);
                for (i, y) in points.into_iter().enumerate() {
                    path.line_to(i as f32 * 96., y);
                }
                path.line_to(768., 432.);
                path.close();
                s.fill_path(&path.finish().unwrap(), color);
            }
        }
        2 => {
            s.clear(rgb(27, 30, 44));
            for (i, line) in [
                "~/Pictures   $  ls -1",
                "Alpine sunset.png",
                "Cabin.png",
                "Summit.png",
                "",
                "~/Pictures   $  pwd",
                "/home/demo/Pictures",
                "",
                "~/Pictures   $  ▎",
            ]
            .into_iter()
            .enumerate()
            {
                let color = if line.starts_with('~') {
                    rgb(139, 226, 194)
                } else {
                    rgb(226, 224, 255)
                };
                fonts.draw_text_role(&mut s, 25., 20. + 40. * i as f32, title, line, color);
            }
        }
        _ => {
            s.fill_round_rect(0., 0., 768., 64., 0., t.surface_container);
            fonts.draw_text_role(&mut s, 28., 16., title, "Home", t.on_surface);
            for (i, label) in [
                "Desktop",
                "Documents",
                "Downloads",
                "Music",
                "Pictures",
                "Public",
                "Templates",
                "Videos",
            ]
            .iter()
            .enumerate()
            {
                let x = 100. + (i % 4) as f32 * 188.;
                let y = 151. + (i / 4) as f32 * 164.;
                fonts.draw_icon_centered(&mut s, x, y, "folder", 88., t.primary);
                fonts.draw_text_centered(&mut s, (x, y + 54.), body, label, t.on_surface);
            }
        }
    }
    s
}

fn floating(
    canvas: &mut Surface,
    shell: &Shell,
    fonts: &mut Fonts,
    t: &Theme,
    origin: (i32, i32),
    meta: &WindowMeta,
    focused: bool,
) {
    let layout = decor_layout(Rectangle::new(origin.into(), SIZE.into()));
    let frame = Frame::new(&layout, false).unwrap();
    let params = DecorParams {
        meta,
        focused,
        maximized: false,
        split: false,
    };
    let backdrop = frame.titlebar(t, focused);
    let title = shell.paint_titlebar(t, fonts, &layout, &backdrop, params, [(false, false); 3]);
    let mut draw = |strip: Rectangle<i32, Logical>, src: &Surface| {
        canvas.blit(
            src,
            SkTransform::from_translate(
                layout.frame.x + strip.loc.x as f32,
                layout.frame.y + strip.loc.y as f32,
            ),
            1.,
            None,
        );
    };
    draw(frame.header, &title);
    for ((edge, _), strip) in frame.shadows(t).into_iter().zip(frame.edges) {
        draw(
            strip,
            &raster(edge, strip.size.w as u32, strip.size.h as u32),
        );
    }
}

fn save(name: &str, canvas: &Surface, rect: Option<tiny_skia::IntRect>) {
    let out = "target/visual-audit";
    std::fs::create_dir_all(out).unwrap();
    let png = match rect {
        Some(rect) => canvas.pixmap.clone_rect(rect).unwrap(),
        None => canvas.pixmap.clone(),
    };
    png.save_png(format!("{out}/{name}.png")).unwrap();
}

#[test]
fn windows_full_hd_visual_regression() {
    const CHILD: &str = "MATERIALAND_WINDOW_FIXTURE";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(std::thread::current().name().unwrap())
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let _ = config::design();
    config::install_design(config::Design::smart_dock_fixture());
    let export = std::env::var_os("MATERIALAND_SAVE_PREVIEWS").is_some();
    let spec = ThemeSpec::default();
    let mut shell = Shell::new_pending_icons(tablet_preview_apps(), spec);
    let mut fonts = Fonts::load().unwrap();
    shell.set_reduce_motion(true);
    set_tablet_preview_state(&mut shell);
    shell.sync_home_context(1920., 1080., false, false);
    let items = [
        ("Notes", "Weekend plans — Notes"),
        ("Photos", "Alpine sunset.png — Photos"),
        ("Terminal", "~/Pictures — Terminal"),
        ("Files", "Home — Files"),
    ]
    .map(|(id, title)| SwitchItem {
        meta: WindowMeta {
            app_id: id.into(),
            title: title.into(),
        },
        minimized: id == "Terminal",
    });
    let layout = SwitchLayout::new((1920, 1080).into(), items.len(), 1);
    let positions = [(780, 392), (352, 174)];
    for (name, t) in [("light", spec.light()), ("dark", spec.dark())] {
        let clients = std::array::from_fn::<_, 4, _>(|i| client(i, &mut fonts, &t));
        let mut canvas = wallpaper::paint_wallpaper(&t, 1920, 1080);
        for i in [1, 0] {
            let origin = positions[i];
            floating(
                &mut canvas,
                &shell,
                &mut fonts,
                &t,
                origin,
                &items[i].meta,
                i == 0,
            );
            canvas.blit(
                &clients[i],
                SkTransform::from_translate(origin.0 as f32, origin.1 as f32),
                1.,
                None,
            );
        }
        paint_preview_taskbar(&mut canvas, &mut shell, &mut fonts, &t, 1920, 1080);
        let width = tray_width(1920.);
        let (bar, _) = shell.render_statusbar(&t, &mut fonts, width);
        let (x, y) = tray_origin(1920., 1080.);
        canvas.blit(
            &raster(
                bar,
                width.ceil() as u32,
                config::design().statusbar.height.ceil() as u32,
            ),
            SkTransform::from_translate(x as f32, y as f32),
            1.,
            None,
        );
        assert_eq!(
            canvas.pixmap.pixel(800, 396),
            clients[0].pixmap.pixel(20, 4)
        );
        if export {
            save(&format!("windows-{name}-full"), &canvas, None);
            save(
                &format!("windows-{name}"),
                &canvas,
                tiny_skia::IntRect::from_xywh(288, 64, 1324, 832),
            );
        }
        canvas.fill_round_rect(0., 0., 1920., 1080., 0., Theme::with_alpha(t.scrim, 0.25));
        let panel = shell.paint_switcher(&mut fonts, &t, layout, &items, None);
        canvas.blit(
            &panel,
            SkTransform::from_translate(layout.panel.x, layout.panel.y),
            1.,
            None,
        );
        for i in layout.visible() {
            let area = layout.preview(i).unwrap();
            let pose = SwitchLayout::fit(SIZE.0, SIZE.1, area);
            let r = pose.target;
            let scale = pose.scale() as f32;
            canvas.blit(
                &clients[i],
                SkTransform::from_scale(scale, scale).post_translate(r.x, r.y),
                1.,
                Some(&round_rect_path(r.x, r.y, r.w, r.h, 14.)),
            );
            let card = layout.card(i);
            let p = canvas
                .pixmap
                .pixel(card.x as u32 + 60, card.bottom() as u32 - 7)
                .unwrap();
            let color = if i == layout.selected {
                t.primary_container
            } else {
                t.surface_container_low
            }
            .to_color_u8();
            assert_eq!(
                (p.red(), p.green(), p.blue()),
                (color.red(), color.green(), color.blue())
            );
        }
        if export {
            save(&format!("switcher-{name}-full"), &canvas, None);
            let r = layout.panel;
            save(
                &format!("switcher-{name}"),
                &canvas,
                tiny_skia::IntRect::from_xywh(
                    r.x as i32 - 117,
                    r.y as i32 - 81,
                    r.w as u32 + 234,
                    r.h as u32 + 139,
                ),
            );
        }
    }
}
