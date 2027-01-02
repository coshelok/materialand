//! Thresholded pointer dragging never turns a drag release into an app launch.
use super::{target::Control, *};
pub struct ShortcutDrag {
    pub app: config::AppEntry,
    pub active: bool,
    start: Point<f64, Logical>,
    edge_time: f32,
    hold: f32,
    menu_opened: bool,
    source: Control,
}
pub(super) fn candidate(state: &mut State, control: Control, pos: Point<f64, Logical>) {
    let app = match control {
        Control::Home(shell::HomeHit::App(i)) => state.shell.home.apps.get(i).cloned(),
        Control::Launcher(LauncherHit::Tile(slot)) => state.shell.result_app(slot).cloned(),
        Control::Dock(index) if shell::android_mode() => dock_items(state)
            .get(index)
            .and_then(|item| item.application())
            .cloned(),
        _ => None,
    };
    state.shortcut_drag = app.map(|app| ShortcutDrag {
        app,
        active: false,
        start: pos,
        edge_time: 0.0,
        hold: 0.,
        menu_opened: false,
        source: control,
    });
}
pub(super) fn motion(state: &mut State, pos: Point<f64, Logical>) -> bool {
    let Some(mut drag) = state.shortcut_drag.take() else {
        return false;
    };
    // A changed query, scroll or window list can revoke the press before
    // the pointer crosses the drag threshold.
    if drag.menu_opened
        && !state
            .shell
            .app_menu
            .as_ref()
            .and_then(shell::AppMenu::shortcut)
            .is_some_and(|app| app.identity() == drag.app.identity())
    {
        return false;
    }
    if !drag.active
        && !drag.menu_opened
        && state.shell.press_launch.is_none()
        && state.shell.home.pressed.is_none()
        && state.shell.press_dock.is_none()
    {
        return false;
    }
    if !drag.active
        && (pos.x - drag.start.x).hypot(pos.y - drag.start.y)
            >= f64::from(config::design().drag.threshold)
    {
        if drag.menu_opened {
            state.shell.close_app_menu();
            drag.menu_opened = false;
        }
        if state.shell.launcher_open
            || state.windows.space.elements().next().is_some()
            || state.overview.open
        {
            show_home(state);
            // The held button still belongs to this drag across the layer
            // change. It must reach release() even when Home settles late.
            state.shell.consume_menu_release = false;
            state.shell.sync_home_context(
                state.display.size.w as f32,
                state.display.size.h as f32,
                true,
                false,
            );
        }
        state.shell.shortcut_error = None;
        state.shell.dragged_identity = Some(drag.app.identity());
        state.shell.home.remove_target =
            shell::android_mode() && matches!(drag.source, Control::Home(_));
        state.shell.cancel_presses();
        drag.active = true;
    }
    let active = drag.active;
    if active {
        state.shell.home.drop_hint = state.shell.home_drop_index(
            state.display.size.w as f32,
            state.display.size.h as f32,
            pos,
        );
    }
    state.shortcut_drag = Some(drag);
    active
}
pub(super) fn release(state: &mut State, pos: Point<f64, Logical>) -> bool {
    let Some(drag) = state.shortcut_drag.take() else {
        return false;
    };
    if !drag.active {
        return drag.menu_opened;
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let mut before = state.shell.home_reorder_snapshot(w, h);
    let size = config::design().launcher.tile_size;
    before.insert(
        drag.app.identity(),
        shell::RectF {
            x: pos.x as f32 - size / 2.0,
            y: pos.y as f32 - config::design().apps.icon_center_y,
            w: size,
            h: size,
        },
    );
    let remove = std::mem::take(&mut state.shell.home.remove_target);
    let result = if remove
        && shell::home_layout(w, h)
            .remove_button()
            .is_some_and(|r| r.contains(pos))
        && state.shell.is_on_home(&drag.app)
    {
        state.shell.toggle_home_app(drag.app)
    } else if (!shell::tablet_mode() || shell::android_mode())
        && state
            .shell
            .dock_rect(w, h, dock_item_count(state))
            .contains(pos)
    {
        if !state.shell.is_pinned(&drag.app) {
            state.shell.toggle_pin(drag.app)
        } else {
            Ok(())
        }
    } else if let Some(index) = state.shell.home_drop_index(w, h, pos) {
        state.shell.place_home_app(drag.app, index)
    } else {
        Ok(())
    };
    if let Err(error) = result {
        state.shell.shortcut_error = Some(format!("Could not save shortcut: {error}"));
    }
    state.shell.home.drop_hint = None;
    state.shell.animate_home_reorder(w, h, before);
    state.shell.cancel_presses();
    true
}
pub(super) fn cancel(state: &mut State) {
    state.shortcut_drag = None;
    state.shell.home.remove_target = false;
    state.shell.dragged_identity = None;
    state.shell.home.drop_hint = None;
}
pub(crate) fn tick(state: &mut State, dt: f32) -> bool {
    let Some(drag) = &mut state.shortcut_drag else {
        return super::gestures::direct::tick_home_hold(state, dt);
    };
    if !drag.active {
        if !shell::android_mode()
            || drag.menu_opened
            || !state.swallowed_buttons.contains(&BTN_LEFT)
            || state.shell.app_menu.is_some()
            || (state.shell.press_launch.is_none()
                && state.shell.home.pressed.is_none()
                && state.shell.press_dock.is_none())
        {
            return false;
        }
        drag.hold += dt;
        if drag.hold >= 0.48 {
            drag.menu_opened = true;
            let (app, source, start) = (drag.app.clone(), drag.source, drag.start);
            state.show_app_menu(app, super::app_menu::anchor(state, source, start));
        }
        return true;
    }
    let d = &config::design().drag;
    let w = state.display.size.w as f32;
    let direction = if (state.cursor.x as f32) < d.page_edge {
        -1
    } else if state.cursor.x as f32 > w - d.page_edge {
        1
    } else {
        0
    };
    if direction == 0 {
        drag.edge_time = 0.0;
        return false;
    }
    drag.edge_time += dt;
    if drag.edge_time >= d.page_delay {
        drag.edge_time = 0.0;
        state
            .shell
            .turn_home_page(w, state.display.size.h as f32, direction);
        state.shell.home.drop_hint =
            state
                .shell
                .home_drop_index(w, state.display.size.h as f32, state.cursor);
    }
    true
}
