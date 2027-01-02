//! Mouse drags on shell-owned space reuse the touchpad panel springs.
//! Neither crossing an edge during a client grab nor a cancelled press can
//! initiate an action, and a release always belongs to its original layer.
use super::*;
use crate::input::{
    navigation,
    target::{target, Control, Target},
};
use shell::{StatusAction, SystemKey};
const DEVICE: &str = "\0materialand-pointer";

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    ShadeItem(Control, u64),
    Button(SystemKey),
    Bottom,
    Status(StatusAction),
    Workspace,
    Drawer(bool),
    Shade,
    ShadeOutside,
    ShadeList(bool),
    Side,
}

#[derive(Clone, Copy)]
enum Action {
    Tap,
    Cancel,
    Panel,
    Page,
    Previous,
    Back,
    PullShade,
    Dismiss(u32, u64),
    ScrollControls,
    ScrollApps,
    ScrollNotices,
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    start: Point<f64, Logical>,
    held: f32,
    pub(super) started: u32,
    origin: Origin,
    action: Action,
    size: (i32, i32),
}

pub(in crate::input) fn active(state: &State) -> bool {
    state.launcher_swipe.direct.is_some()
}

pub(in crate::input) fn tick_home_hold(state: &mut State, dt: f32) -> bool {
    let Some(drag) = state.launcher_swipe.direct.as_mut() else {
        return false;
    };
    if drag.origin != Origin::Workspace
        || !matches!(drag.action, Action::Tap)
        || !state.swallowed_buttons.contains(&BTN_LEFT)
    {
        return false;
    }
    drag.held += dt;
    if drag.held >= 0.48 {
        let point = drag.start;
        if drag.size == (state.display.size.w, state.display.size.h)
            && origin(state) == Some(Origin::Workspace)
            && !state.pointer.is_grabbed()
        {
            cancel_swipe(state);
            state.shell.open_home_menu(point);
            // Opening the menu under a held finger does not choose a row.
            state.shell.consume_menu_release = true;
        } else {
            cancel_swipe(state);
        }
    }
    true
}

fn origin(state: &State) -> Option<Origin> {
    let p = state.cursor;
    let (w, h) = (state.display.size.w as f64, state.display.size.h as f64);
    if !state
        .shell
        .statusbar_visible(state.has_fullscreen_window(), state.overview.visible())
        || state.shell.app_menu.is_some()
        || state.shell.power_open
        || state.shell.power_progress() > 0.001
    {
        return None;
    }
    let hit = target(state, p);
    match hit {
        Target::Shell(Control::Status(action)) => Some(Origin::Status(action)),
        Target::Shell(Control::System(key)) => Some(Origin::Button(key)),
        Target::Shell(control @ Control::Notification(_)) => Some(Origin::ShadeItem(
            control,
            state.shell.notifications.revision,
        )),
        Target::Shell(control @ Control::Media(_)) => {
            Some(Origin::ShadeItem(control, state.shell.media_revision))
        }
        Target::Shell(control @ Control::Connection(_)) => {
            Some(Origin::ShadeItem(control, state.shell.status_revision))
        }
        Target::Shell(
            control @ (Control::Quick(_)
            | Control::Chip(_)
            | Control::ConnectionSettings
            | Control::ConnectionPage(_)
            | Control::ShadePage
            | Control::ShadeHeader(_)
            | Control::ShadeSettings
            | Control::EditTiles
            | Control::AppearancePage
            | Control::Style(_)
            | Control::AppearanceRetry),
        ) => Some(Origin::ShadeItem(control, 0)),
        Target::Window(_) => None,
        _ if p.y > h - 21. && !matches!(hit, Target::Shell(Control::Dock(_))) => {
            Some(Origin::Bottom)
        }
        _ if (p.x < 12. || p.x > w - 12.)
            && (state.shell.launcher_open
                || state.shell.quick_settings_open
                || state.overview.open) =>
        {
            Some(Origin::Side)
        }
        Target::Desktop
            if state.windows.space.elements().next().is_none()
                && SwipeContext::current(state) == SwipeContext::Desktop =>
        {
            Some(Origin::Workspace)
        }
        Target::Shell(Control::Launcher(LauncherHit::Inside)) => {
            let (w, h) = (w as f32, h as f32);
            let local = state
                .shell
                .launcher_placement(w, h, state.shell.launcher_progress())
                .unmap(p);
            Some(Origin::Drawer(
                state.shell.launcher_scroll() > 0.
                    && state.shell.result_layout(w, h).viewport.contains(local),
            ))
        }
        Target::Shell(Control::Block)
            if state.shell.quick_settings_open
                && !state.shell.calendar.open
                && !state.shell.brightness_open =>
        {
            let (w, h) = (w as f32, h as f32);
            if !state.shell.shade_visible_contains(w, h, p) {
                return Some(Origin::ShadeOutside);
            }
            let split = shell::shade_split(w);
            let notices = if split {
                shell::notification_panel(w, h).contains(p)
            } else {
                state.shell.notifications_open
            };
            let r = shell::quick_settings_rect(w, h);
            let top = if notices {
                shell::notification_top(w)
            } else if state.shell.connection_page.is_some() {
                shell::connection_content_top()
            } else {
                shell::controls_header(r, state.shell.appearance_page)
            };
            let limit = if notices {
                state.shell.notification_scroll_max(w, h)
            } else {
                state.shell.shade_scroll_limit(w, h)
            };
            if limit > 0. && p.y >= f64::from(r.y + top) {
                Some(Origin::ShadeList(notices))
            } else {
                Some(Origin::Shade)
            }
        }
        _ => None,
    }
}

pub(in crate::input) fn begin(state: &mut State, button: u32, time: u32) -> bool {
    if !shell::android_mode()
        || button != BTN_LEFT
        || !state.swallowed_buttons.is_empty()
        || !state.forwarded_buttons.is_empty()
        || state.shortcut_drag.is_some()
    {
        return false;
    }
    let Some(origin) = origin(state) else {
        return false;
    };
    state.shell.decoration_controls.cancel_title();
    let context = SwipeContext::current(state);
    state.launcher_swipe.begin(DEVICE.into(), 3, true);
    state.launcher_swipe.context = Some(context);
    state.launcher_swipe.direct = Some(Drag {
        origin,
        held: 0.,
        start: state.cursor,
        started: time,
        action: Action::Tap,
        size: (state.display.size.w, state.display.size.h),
    });
    if let Origin::ShadeItem(
        control @ (Control::Quick(_) | Control::Chip(_) | Control::Style(_)),
        _,
    ) = origin
    {
        crate::input::target::press(state, control, state.cursor);
    }
    if let Origin::Button(key) = origin {
        let size = state.display.size;
        state
            .shell
            .press_system_key(size.w as f32, size.h as f32, key);
    }
    state.swallowed_buttons.insert(button);
    state.shell.consume_menu_release = true;
    true
}

impl Drag {
    fn resolve(
        self,
        delta: Point<f64, Logical>,
        context: SwipeContext,
        fingers: &mut u32,
    ) -> Action {
        use Action::*;
        let horizontal = delta.x.abs() > delta.y.abs() * 1.25;
        let vertical = delta.y.abs() > delta.x.abs() * 1.25;
        let up = delta.y < 0.;
        let on_desktop = context == SwipeContext::Desktop;
        match self.origin {
            Origin::ShadeItem(Control::Notification(hit), revision) if horizontal => {
                hit.card().map_or(Cancel, |id| Dismiss(id, revision))
            }
            Origin::ShadeItem(Control::Notification(_) | Control::Media(_), _) if vertical => {
                ScrollNotices
            }
            Origin::ShadeItem(
                Control::Quick(_)
                | Control::Chip(_)
                | Control::Connection(_)
                | Control::ConnectionPage(_)
                | Control::AppearancePage
                | Control::Style(_),
                _,
            ) if vertical => ScrollControls,
            Origin::Workspace if horizontal => Page,
            Origin::Workspace if vertical => Panel,
            Origin::Status(_) if vertical && !up && on_desktop => Panel,
            Origin::Status(_) if vertical && !up && context == SwipeContext::Launcher => PullShade,
            Origin::Drawer(false) if vertical && !up => Panel,
            Origin::Drawer(_) if vertical => ScrollApps,
            Origin::ShadeList(true) if vertical => ScrollNotices,
            Origin::ShadeList(false) if vertical => ScrollControls,
            Origin::Shade | Origin::ShadeOutside if vertical && up => Panel,
            Origin::Side if horizontal => Back,
            Origin::Bottom | Origin::Button(SystemKey::Home) if vertical && up && on_desktop => {
                *fingers = 4;
                Panel
            }
            Origin::Bottom | Origin::Button(SystemKey::Home)
                if vertical && up && context == SwipeContext::Shade =>
            {
                Panel
            }
            Origin::Bottom | Origin::Button(SystemKey::Home)
                if horizontal && on_desktop && !shell::button_navigation() =>
            {
                Previous
            }
            Origin::Bottom if horizontal && on_desktop => Previous,
            _ => Cancel,
        }
    }
}
pub(super) fn cancel_control(state: &mut State) {
    state.shell.release_notice(false);
    if matches!(
        state.launcher_swipe.direct.map(|d| d.origin),
        Some(Origin::ShadeItem(..))
    ) {
        if let Some(action) = state.shell.press_tile.take() {
            state
                .shell
                .press_end(PressKey::Tile(shell::quick_action_index(action)));
        }
        if let Some(chip) = state.shell.press_chip.take() {
            state.shell.press_end(PressKey::Chip(chip));
        }
        if let Some(hit) = state.shell.press_style.take() {
            state.shell.press_end(PressKey::Style(hit.slot));
        }
    }
}
pub(in crate::input) fn motion(state: &mut State, time: u32) -> bool {
    if !shell::android_mode() {
        return false;
    }
    let Some(mut drag) = state.launcher_swipe.direct else {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        state.shell.navigation_hover = if state
            .shell
            .statusbar_visible(state.has_fullscreen_window(), state.overview.visible())
            && state.shell.app_menu.is_none()
            && !state.shell.power_open
        {
            state.shell.system_key(w, h, state.cursor)
        } else {
            None
        };
        return false;
    };
    if drag.size != (state.display.size.w, state.display.size.h) || state.pointer.is_grabbed() {
        cancel_swipe(state);
        return true;
    }
    let delta = state.cursor - drag.start;
    if matches!(drag.action, Action::Tap) && delta.x.hypot(delta.y) > 12. {
        state.shell.release_system_key();
        let context = SwipeContext::current(state);
        drag.action = if state.launcher_swipe.context == Some(context) {
            drag.resolve(delta, context, &mut state.launcher_swipe.fingers)
        } else {
            Action::Cancel
        };
        cancel_control(state);
        if matches!(drag.action, Action::Page) {
            state.launcher_swipe.page = Some(PageDrag::begin(state, true));
        }
        if matches!(drag.action, Action::Dismiss(..)) {
            state.launcher_swipe.sample = Some((drag.started, 0.));
        }
        state.launcher_swipe.direct = Some(drag);
    }
    let (w, h) = (drag.size.0 as f32, drag.size.1 as f32);
    if matches!(drag.action, Action::ScrollApps) {
        let dy = state.launcher_swipe.y - delta.y;
        state.shell.scroll_launcher(w, h, dy as f32);
        state.shell.follow_touchpad_scroll();
        state.launcher_swipe.y = delta.y;
    }
    if matches!(drag.action, Action::ScrollControls | Action::ScrollNotices) {
        let dy = state.launcher_swipe.y - delta.y;
        let right = matches!(drag.action, Action::ScrollNotices) && shell::shade_split(w);
        state.shell.drag_shade_list(w, h, dy as f32, right);
        state.launcher_swipe.y = delta.y;
    }
    if let Action::Dismiss(id, revision) = drag.action {
        // This gesture owns the same clock and filter as panel pulls.
        let swipe = &mut state.launcher_swipe;
        if let Some((last, previous)) = swipe.sample {
            if delta.x == previous {
                return true;
            }
            let elapsed = time.wrapping_sub(last);
            if (1..=100).contains(&elapsed) {
                let speed = (delta.x - previous) as f32 * 1000. / elapsed as f32;
                swipe.velocity =
                    crate::motion::filtered_velocity(swipe.velocity, speed, elapsed, 4000.);
            } else if elapsed > 100 {
                swipe.velocity = 0.;
            }
        }
        swipe.sample = Some((time, delta.x));
        state.shell.drag_notice(id, revision, delta.x as f32);
    }
    if matches!(drag.action, Action::Panel | Action::Page) {
        let dx = delta.x - state.launcher_swipe.x;
        let dy = delta.y - state.launcher_swipe.y;
        swipe_update(state, DEVICE, dx, dy, time);
    }
    true
}

pub(in crate::input) fn end(state: &mut State, time: u32) -> bool {
    let Some(drag) = state.launcher_swipe.direct else {
        return false;
    };
    state.shell.consume_menu_release = false;
    state.shell.release_system_key();
    if drag.size != (state.display.size.w, state.display.size.h) || !shell::android_mode() {
        cancel_swipe(state);
        return true;
    }
    if matches!(drag.action, Action::Panel | Action::Page) {
        swipe_end(state, DEVICE, false, time);
        return true;
    }
    let matched = matches!(drag.action, Action::Tap) && origin(state) == Some(drag.origin);
    if !matched && !matches!(drag.action, Action::Dismiss(..)) {
        cancel_control(state);
    }
    let swipe = std::mem::take(&mut state.launcher_swipe);
    if swipe.context != Some(SwipeContext::current(state)) {
        state.shell.cancel_notice();
        return true;
    }
    let delta = state.cursor - drag.start;
    let enough = delta.x.abs() >= 64.;
    match drag.action {
        Action::Tap if matched => match drag.origin {
            Origin::ShadeItem(Control::Quick(_) | Control::Chip(_) | Control::Style(_), _) => {
                finish_compositor_press(state, state.cursor)
            }
            Origin::ShadeItem(control, _) => {
                crate::input::target::press(state, control, state.cursor);
                state.shell.consume_menu_release = false;
            }
            Origin::Button(key) => navigation::system(state, key, time),
            Origin::Status(action) => navigation::status_action(state, action),
            Origin::ShadeOutside => state.shell.set_quick_settings_open(false),
            _ => {}
        },
        Action::Dismiss(id, revision) => {
            let velocity = if swipe
                .sample
                .is_some_and(|(last, _)| time.wrapping_sub(last) <= 100)
            {
                swipe.velocity
            } else {
                0.
            };
            let dismiss = state.shell.notice_drag.is_some_and(|(held, seen, dx)| {
                let outward = velocity * dx.signum();
                // A short, deliberate flick can finish a swipe. A brisk reversal
                // cancels even a long drag, including a re-grab on the way home.
                held == id
                    && seen == revision
                    && revision == state.shell.notifications.revision
                    && delta.x.abs() > delta.y.abs() * 1.25
                    && dx.abs() >= 48.
                    && (dx.abs() >= 88. || outward > 800.)
                    && outward > -420.
            });
            state.shell.release_notice_with_velocity(dismiss, velocity);
            if !dismiss {
                return true;
            }
            crate::input::target::press(
                state,
                Control::Notification(shell::NotificationHit::Dismiss(id)),
                state.cursor,
            );
            state.shell.consume_menu_release = false;
        }
        Action::Previous if enough => crate::input::home::previous_task(state),
        Action::Back if enough => {
            navigation::back(state);
        }
        Action::PullShade if delta.y >= 64. => navigation::open_shade(state, true),
        _ => {}
    }
    true
}
