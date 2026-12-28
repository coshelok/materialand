use super::*;
use crate::desktop::split::Side;

const UP: u32 = 111;
const LEFT: u32 = 113;
const RIGHT: u32 = 114;
const DOWN: u32 = 116;
const SUPER: u32 = 133;
const SHIFT: u32 = 50;
const ENTER: u32 = 36;
const ESC: u32 = 9;

impl Harness {
    fn super_key(&mut self, arrow: u32) {
        self.key(SUPER, true);
        self.tap(arrow);
        self.key(SUPER, false);
    }
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn window_keys_pick_either_side_then_focus_expand_restore_and_minimize() {
    let mut h = Harness::new();
    let a = h.window("Notes", 90);
    let b = h.window("Terminal", 130);
    h.state.minimize_window(&a);
    h.super_key(RIGHT);
    assert!(h.state.overview.open);
    let choice = h.state.overview.pending_split.as_ref().unwrap();
    assert_eq!(choice.window, b);
    assert_eq!(choice.side, Side::Right);
    assert_eq!(h.state.overview.items[h.state.overview.selected].window, a);
    assert!(h.state.window_props(&a).minimized);
    h.tap(ESC);
    assert!(h.state.overview.open);
    assert!(h.state.overview.pending_split.is_none());
    assert!(h.state.overview.notice.is_none());
    h.tap(ESC);
    assert!(!h.state.overview.open);
    assert!(h.state.window_props(&a).minimized);
    h.super_key(LEFT);
    assert_eq!(
        h.state.overview.pending_split.as_ref().unwrap().side,
        Side::Left
    );
    h.super_key(RIGHT);
    h.tap(ENTER);
    h.pump();
    assert!(!h.state.overview.open);
    let split = h.state.split.as_ref().unwrap();
    assert_eq!((&split.left, &split.right), (&a, &b));
    assert!(!h.state.window_props(&a).minimized);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    h.super_key(RIGHT);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    h.super_key(LEFT);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    h.super_key(UP);
    h.pump();
    assert!(h.state.split.is_none());
    assert!(h.state.window_props(&a).maximized);
    h.super_key(DOWN);
    h.pump();
    assert!(!h.state.window_props(&a).maximized);
    assert!(!h.state.window_props(&a).minimized);
    h.super_key(DOWN);
    h.pump();
    assert!(h.state.window_props(&a).minimized);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    assert!(h.state.swallowed_keys.is_empty());
    assert!(h.state.keyboard.pressed_keys().is_empty());
    h.state.set_fullscreen(&b, true);
    h.pump();
    h.super_key(DOWN);
    h.pump();
    assert!(!h.state.window_props(&b).fullscreen && !h.state.window_props(&b).minimized);
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn split_resize_coalesces_keys_and_keeps_grid_sized_clients_interactive() {
    let mut h = Harness::new();
    let a = h.window("Notes", 90);
    let b = h.window("Terminal", 130);
    h.super_key(LEFT);
    h.tap(ENTER);
    h.pump();
    assert_eq!(h.state.split.as_ref().unwrap().left, b);
    h.state.shell.set_reduce_motion(false);
    let start = h.state.split_divider().unwrap();
    for w in &mut h.client.windows {
        w.defer_configures = true;
    }
    h.key(SUPER, true);
    h.key(SHIFT, true);
    h.tap(RIGHT);
    h.tap(RIGHT);
    h.key(SHIFT, false);
    h.key(SUPER, false);
    for _ in 0..180 {
        h.state.tick_split(1. / 120.);
    }
    h.pump();
    let final_x = h.state.split_divider().unwrap().x;
    assert!((final_x - start.x - h.state.available_area().size.w as f32 * 0.1).abs() <= 1.);
    for (index, window) in [&a, &b].into_iter().enumerate() {
        let pending = &h.client.windows[index].pending_configures;
        assert_eq!(pending.len(), 1, "a single final configure per window");
        let (serial, (width, height)) = pending[0];
        let size = h.state.split_area_for(window).unwrap().size;
        assert_eq!((width, height), (size.w, size.h));
        // A terminal can only fit complete cells. Its accepted geometry is
        // smaller than the suggested size and should receive clicks again.
        let actual = if index == 1 {
            (width - 7, height - 15)
        } else {
            (width, height)
        };
        h.client
            .commit_configure(index, serial, actual, &h.queue.handle());
    }
    h.pump();
    for window in [&a, &b] {
        let frame = h.state.window_frame_rect(window).unwrap();
        assert!(h.state.window_transition_contour(window, frame).is_none());
        let center = (
            f64::from(frame.x + frame.w * 0.5),
            f64::from(frame.y + frame.h * 0.5),
        )
            .into();
        assert!(
            matches!(h.state.window_under(center), Some(hit_test::WindowHit::Client{window:hit,..}) if &hit == window)
        );
    }

    h.state.cursor = (f64::from(final_x + start.w / 2.), 120.).into();
    h.state.begin_split_drag();
    h.state.move_split_divider(750.);
    let r = h.state.split_divider().unwrap();
    assert!(
        (r.x + r.w / 2. - 750.).abs() <= 1.,
        "direct grab stays under the cursor"
    );
    h.client.windows[0].surface.attach(None, 0, 0);
    h.client.windows[0].surface.commit();
    h.pump();
    assert!(h.state.split.is_none());
    assert!(!h.state.window_has_content(&a));
    assert!(matches!(h.state.interaction, Interaction::None));
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn split_rejects_fixed_dialog_and_reflows_when_client_limits_change() {
    let mut h = Harness::new();
    let a = h.window("Notes", 90);
    let dialog = h.window_with_role("Dialog", 115, Some(0), Some((480, 320)));
    let b = h.window("Terminal", 130);
    assert!(!h.state.start_split(b.clone(), dialog, Side::Left));
    assert!(h.state.split.is_none());
    assert!(h.state.start_split(a.clone(), b.clone(), Side::Left));
    h.pump();
    let set_min_width = |h: &mut Harness, index: usize, width| {
        let client = &h.client.windows[index];
        client.top.set_min_size(width, 300);
        client.surface.commit();
        h.pump();
    };
    set_min_width(&mut h, 0, 1200);
    assert!(h.state.split.is_some());
    assert!(a.geometry().size.w >= 1200);
    set_min_width(&mut h, 1, 360); // Unpaired dialog
    assert!(h.state.split.is_some());
    set_min_width(&mut h, 2, 1100); // Right pane
    assert!(h.state.split.is_none());
}
