//! Context menus only use known launchable desktop entries, never window titles as commands.
use super::target::Control;
use super::*;
pub(super) fn open(state: &mut State, control: Control, point: Point<f64, Logical>) {
    let app = match control {
        Control::Home(shell::HomeHit::App(i)) => state.shell.home.apps.get(i).cloned(),
        Control::Dock(i) => dock_items(state)
            .get(i)
            .and_then(DockItem::application)
            .cloned(),
        Control::Launcher(LauncherHit::Tile(slot)) => state.shell.result_app(slot).cloned(),
        _ => None,
    };
    if let Some(app) = app {
        state.show_app_menu(app, point);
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
    match row {
        0 => state.shell.activate_pin_menu(),
        1 => state.shell.activate_home_menu(),
        _ => {
            let item = row - 2;
            let command = menu
                .app
                .action_command(item, &state.shell.terminal)
                .map(|args| {
                    (
                        args,
                        format!("{} · {}", menu.app.name, menu.app.actions[item].name),
                    )
                });
            let window = item
                .checked_sub(menu.app.actions.len())
                .and_then(|i| menu.windows.get(i))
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
