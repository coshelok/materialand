//! Context menus only use known launchable desktop entries, never window titles as commands.
use super::target::Control;
use super::*;

// Use the painted icon as the origin even for a press on its text or at
// the edge of a cell. Pointer, long press and keyboard share the same pivot.
pub(super) fn anchor(
    state: &State,
    control: Control,
    fallback: Point<f64, Logical>,
) -> Point<f64, Logical> {
    if !shell::android_mode() {
        return fallback;
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let icon = match control {
        Control::Home(shell::HomeHit::App(i)) => {
            shell::app_icon_rect(state.shell.home_tile_rect(w, h, i))
        }
        Control::Dock(i) => state.shell.dock_item_rect(w, h, dock_item_count(state), i),
        Control::Launcher(LauncherHit::Tile(slot)) => {
            let Some(icon) = launcher_launch_origin(state, slot) else {
                return fallback;
            };
            icon
        }
        _ => return fallback,
    };
    (
        f64::from(icon.x + icon.w / 2.),
        f64::from(icon.y + icon.h / 2.),
    )
        .into()
}

pub(super) fn open(state: &mut State, control: Control, point: Point<f64, Logical>) {
    use crate::desktop::overview::{OverviewAction, OverviewHit};
    let app = match control {
        Control::Overview(hit)
            if shell::android_mode()
                && state.overview.visible_split_choice().is_none()
                && matches!(hit.action, OverviewAction::Select | OverviewAction::Options) =>
        {
            state.overview_action(OverviewHit {
                action: OverviewAction::Options,
                ..hit
            });
            return;
        }
        Control::Home(shell::HomeHit::App(i)) => state.shell.home.apps.get(i).cloned(),
        Control::Dock(i) => dock_items(state)
            .get(i)
            .and_then(DockItem::application)
            .cloned(),
        Control::Launcher(LauncherHit::Tile(slot)) => state.shell.result_app(slot).cloned(),
        _ => None,
    };
    if let Some(app) = app {
        state.show_app_menu(app, anchor(state, control, point));
    }
}

impl State {
    pub fn show_app_menu(&mut self, app: config::AppEntry, point: Point<f64, Logical>) {
        let identity = app.identity();
        let mut windows = dock_items(self)
            .iter()
            .filter_map(|item| match item {
                DockItem::Focus {
                    window,
                    app: Some(candidate),
                    ..
                } if candidate.identity() == identity => {
                    Some((window.clone(), self.window_meta(window).title))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        windows.sort_by_cached_key(|(window, _)| {
            std::cmp::Reverse(self.windows.recent.iter().rposition(|w| w == window))
        });
        self.shell.open_app_menu(app, point, windows);
    }
}

/// Use the same snapshot for a press and its release. A window that closed
/// meanwhile must not redirect the click to another task.
pub(super) fn activate(state: &mut State, row: usize) {
    let Some(menu) = &state.shell.app_menu else {
        return;
    };
    let (app, windows) = match &menu.target {
        shell::MenuTarget::Home => {
            let size = state.display.size;
            let (w, h) = (size.w as f32, size.h as f32);
            if let Some(i) = row.checked_sub(menu.len()) {
                if let Some(&choice) = shell::WALLPAPERS.get(i) {
                    if choice.edits().wallpaper != Some(&config::design().android.wallpaper) {
                        state.edit_style(choice);
                    }
                }
                return;
            }
            let origin = menu.layout(w, h).button(row);
            state.shell.close_app_menu();
            match row {
                0 => {
                    super::navigation::open_shade(state, true);
                    state.shell.set_style_page(true, false);
                }
                1 => state.shell.open_widget_editor(w, h),
                _ => super::home::open_settings_page(state, "desktop", Some(origin)),
            }
            return;
        }
        shell::MenuTarget::Shortcut { app, windows } => (app, windows),
        shell::MenuTarget::Task { window, .. } => {
            use crate::desktop::overview::{OverviewAction, OverviewHit};
            let index = state
                .overview
                .items
                .iter()
                .position(|item| &item.window == window);
            state.shell.close_app_menu();
            if let Some(index) = index.filter(|_| state.overview.open) {
                let action = match row {
                    0 => OverviewAction::Select,
                    1 => OverviewAction::Split,
                    2 => OverviewAction::Close,
                    _ => return,
                };
                state.overview_action(OverviewHit { index, action });
            }
            return;
        }
    };
    match row {
        0 => state.shell.activate_pin_menu(),
        1 => state.shell.activate_home_menu(),
        _ => {
            let item = row - 2;
            let command = app
                .action_command(item, &state.shell.terminal)
                .map(|args| (args, format!("{} · {}", app.name, app.actions[item].name)));
            let window = item
                .checked_sub(app.actions.len())
                .and_then(|i| windows.get(i))
                .map(|(window, _)| window.clone());
            close_launcher(state);
            state.overview.close(state.shell.reduce_motion);
            if let Some((command, label)) = command {
                state.launches.spawn_program(&command, &label);
            } else if let Some(window) = window {
                if state.windows.order.contains(&window) && state.window_has_content(&window) {
                    super::home::focus_task(state, window, None);
                }
            }
        }
    }
}
