use super::editor::{Action, Controls};
use super::*;
const W: f32 = 1920.;
const H: f32 = 1080.;
fn center(r: RectF) -> Cursor {
    ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into()
}
fn button(shell: &Shell, w: f32, h: f32, action: Action) -> Cursor {
    let b = &shell.home.board;
    let c = Controls::new(b, w, h);
    let r = c.buttons.iter().find(|(a, _)| *a == action).unwrap().1;
    center(b.placement(c.panel).map_rect(r))
}
fn selected(s: &Shell) -> &Slot {
    let edit = s.home.board.edit.as_ref().unwrap();
    &edit.slots[edit.selected.unwrap()]
}
fn click(s: &mut Shell, p: Cursor) {
    s.widget_button(p, true);
    s.widget_button(p, false);
}

#[test]
fn android_board_drag_resize_cancel_and_restart_preserve_placement() {
    if !config::android_test() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("materialand-board-edit-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("widgets")).unwrap();
    std::fs::write(
        dir.join("widgets/today.json"),
        include_str!("../../../../examples/widgets/today.json"),
    )
    .unwrap();
    let path = dir.join("widgets.json");
    let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
    s.home.board.load(path.clone());
    s.sync_home_context(W, H, true, false);
    s.open_widget_editor(W, H);
    assert!(
        !s.manual_widgets(),
        "Home must stay in place under the first picker"
    );
    s.widget_key(Keysym::Page_Down, false);
    let p = button(&s, W, H, Action::Pick(6));
    let target: Cursor = (900., 575.).into();
    s.widget_button(p, true);
    s.widget_motion(target);
    s.widget_key(Keysym::Escape, false);
    s.widget_button(target, false);
    let restored = s.home.board.edit.as_ref().unwrap();
    assert!(!restored.slots.iter().any(|slot| slot.id == "today"));
    assert_eq!(restored.picker, Some(6));
    assert!(restored.reset && restored.initial);
    assert!(!s.manual_widgets());
    s.widget_button(p, true);
    s.widget_motion(target);
    let area = canvas(home_layout(W, H));
    let rect = geometry(selected(&s), area, 0.).target;
    assert!((center(rect).x - target.x).abs() < 0.1);
    assert!((center(rect).y - target.y).abs() < 0.1);
    s.widget_button(target, false);
    assert_eq!(selected(&s).id, "today");
    let handle = (
        f64::from(rect.right() - 15.),
        f64::from(rect.bottom() - 15.),
    )
        .into();
    s.widget_button(handle, true);
    s.widget_motion(
        (
            f64::from(rect.right() + 80.),
            f64::from(rect.bottom() + 34.),
        )
            .into(),
    );
    assert!(selected(&s).scale > 1.);
    s.cancel_widget_drag();
    assert_eq!(selected(&s).scale, 1.);
    s.widget_key(Keysym::plus, false);
    s.widget_key(Keysym::Page_Down, false);
    let saved = selected(&s).clone();
    assert_eq!(saved.page, 1);
    assert!(saved.scale > 1.);
    s.widget_key(Keysym::Return, false);
    assert!(!s.editing_widgets());
    let mut next = Shell::new_pending_icons(vec![], ThemeSpec::default());
    next.home.board.load(path.clone());
    assert!(next.home.board.slots().unwrap().contains(&saved));
    next.open_widget_editor(W, H);
    next.widget_key(Keysym::Page_Down, false);
    next.widget_key(Keysym::Return, false);
    next.widget_key(Keysym::Delete, false);
    next.widget_key(Keysym::Escape, false);
    assert!(next.home.board.slots().unwrap().contains(&saved));
    next.open_widget_editor(W, H);
    next.widget_key(Keysym::Escape, false);
    let reset = button(&next, W, H, Action::Reset);
    click(&mut next, reset);
    next.widget_key(Keysym::Return, false);
    assert!(Store::load(path).unwrap().slots.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn android_board_layout_scales_and_reuses_content_while_dragging() {
    if !config::android_test() {
        return;
    }
    let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
    let mut fonts = Fonts::load().unwrap();
    let t = ThemeSpec::default().dark();
    s.sync_home_context(W, H, true, false);
    for (w, h) in [(320., 640.), (640., 320.), (800., 480.), (W, H)] {
        s.open_widget_editor(w, h);
        let controls = Controls::new(&s.home.board, w, h);
        for (action, r) in &controls.buttons {
            assert!(r.x >= 0. && r.y >= 0. && r.right() <= w && r.bottom() <= h);
            assert!(controls.panel.contains(center(*r)));
            assert!(!controls
                .buttons
                .iter()
                .any(|(other, b)| other != action && b.contains(center(*r))));
        }
        let p = button(&s, w, h, Action::Pick(0));
        s.render_widget_editor(&t, &mut fonts, w, h);
        click(&mut s, p);
        assert!(s.manual_widgets());
        s.close_widget_editor(false);
    }
    s.set_reduce_motion(true);
    s.open_widget_editor(W, H);
    s.widget_key(Keysym::Return, false);
    s.widget_key(Keysym::Page_Down, false);
    let at = center(geometry(selected(&s), canvas(home_layout(W, H)), 1.).target);
    s.widget_button(at, true);
    let mut pixels = None;
    for dx in [0., 26., 120., 310., 18.] {
        s.widget_motion((at.x + dx, at.y + 120.).into());
        s.render_home(&t, &mut fonts, W, H);
        let current = s.home.board.textures[&selected(&s).id]
            .as_ref()
            .unwrap()
            .surface
            .pixmap
            .data()
            .as_ptr();
        assert_eq!(*pixels.get_or_insert(current), current);
    }
    s.widget_button(at, false);
    s.widget_key(Keysym::Return, false);
    let screen = geometry(
        &s.home
            .board
            .slots()
            .unwrap()
            .iter()
            .find(|slot| slot.page == 1)
            .unwrap()
            .clone(),
        canvas(home_layout(W, H)),
        1.,
    )
    .target;
    assert_eq!(s.home_hit(W, H, center(screen)), Some(HomeHit::Calendar));
    assert_ne!(
        s.home_hit(W, H, (screen.x as f64, screen.y as f64).into()),
        Some(HomeHit::Calendar)
    );
}
