//! Shell chrome in back-to-front paint order.
use super::{scene::UiElement, uploads::*};
use crate::{
    desktop::{Interaction, State},
    input,
    theme::Theme,
};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Physical, Size},
};
pub(super) fn paint(
    state: &mut State,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    theme: Theme,
    opening_windows: Vec<Vec<UiElement>>,
) -> Vec<UiElement> {
    let mut elements = Vec::new();
    let (win_w, win_h) = (size.w as f32, size.h as f32);
    let fullscreen = state.has_fullscreen_window();
    // Dock.
    let dock_alpha = state.shell.shade_background_visibility();
    if !state.shell.placing_widgets()
        && dock_alpha > 0.001
        && (!fullscreen || state.overview.visible())
    {
        let items = input::dock_items(state);
        let focused = state.windows.focused.clone();
        let dock = state.shell.render_dock(
            &theme,
            &mut state.fonts,
            win_w,
            win_h,
            &items,
            focused.as_ref(),
        );
        push_overlay(&mut elements, renderer, &dock, dock_alpha);
    }
    if !fullscreen && !crate::shell::tablet_mode() && !crate::shell::smart_dock() {
        let focused = state.windows.focused.clone();
        // Top bar.
        let title = focused
            .as_ref()
            .map(|w| state.window_meta(w).title)
            .unwrap_or_else(|| "Materialand".to_string());
        let (topbar, topbar_loc) =
            state
                .shell
                .render_topbar(&theme, &mut state.fonts, win_w, &title, None);
        push_buffer(
            &mut elements,
            renderer,
            &topbar,
            (topbar_loc.x, topbar_loc.y),
            None,
        );
    }

    let width = crate::shell::tray_width(win_w);
    if crate::shell::smart_dock() && width > 0.0 && (!fullscreen || state.overview.visible()) {
        let (buffer, _) = state
            .shell
            .render_statusbar(&theme, &mut state.fonts, width);
        let loc = crate::shell::tray_origin(win_w, win_h);
        push_buffer(&mut elements, renderer, &buffer, loc, None);
    }
    let shade_p = state.shell.quick_settings_progress().clamp(0.0, 1.0);
    if shade_p > 0.001 && !crate::shell::shade_reveals() {
        let layer = crate::shell::LayerFrame {
            rounded: None,
            source: None,
            buffer: state.shell.scrim_buffer(&theme),
            loc: (0.0, 0.0).into(),
            size: Some((win_w as i32, win_h as i32).into()),
        };
        push_layer(
            &mut elements,
            renderer,
            &layer,
            Some(
                crate::motion::smooth_opacity(shade_p)
                    * crate::config::design().launcher.scrim_alpha,
            ),
            None,
        );
    }
    // Compact quick-settings sheet, anchored below the top bar.
    let quick_settings_p = state.shell.quick_settings_progress();
    if state.shell.quick_settings_open || quick_settings_p > 0.001 {
        let variant = state.theme_spec.variant;
        let frame = state.shell.render_quick_settings(
            &theme,
            &mut state.fonts,
            win_w,
            win_h,
            quick_settings_p,
            state.brightness,
            variant,
            None,
        );
        if let Some(reveal) = state
            .shell
            .shade_color_reveal(&theme, win_w, win_h, &frame)
            .filter(|_| super::reveal::program(renderer).is_some())
        {
            // The output scrim and the live notification column are drawn
            // once. Only the opaque control panel receives the reveal mask.
            let (layer, alpha) = reveal.scrim;
            push_layer(&mut elements, renderer, layer, Some(*alpha), None);
            for (layer, alpha) in reveal.base {
                push_layer(&mut elements, renderer, layer, Some(*alpha), None);
            }
            for (layer, alpha) in reveal.top {
                push_layer(
                    &mut elements,
                    renderer,
                    layer,
                    Some(*alpha),
                    Some(reveal.mask),
                );
            }
            for (layer, alpha) in reveal.notices {
                push_layer(&mut elements, renderer, layer, Some(*alpha), None);
            }
        } else {
            push_overlay(&mut elements, renderer, &frame, 1.0);
        }
    }

    // Launcher overlay. Grows out of the control that opened it; skipped once
    // fully closed.
    let launcher_p = state.shell.launcher_progress();
    if state.shell.launcher_open || launcher_p > 0.001 {
        let frame =
            state
                .shell
                .render_launcher(&theme, &mut state.fonts, win_w, win_h, launcher_p, None);
        push_overlay(&mut elements, renderer, &frame, 1.0);
    }

    if state
        .shell
        .statusbar_visible(fullscreen, state.overview.visible())
    {
        let (buffer, loc) = state
            .shell
            .render_statusbar(&theme, &mut state.fonts, win_w);
        push_buffer(&mut elements, renderer, &buffer, (loc.x, loc.y), None);
        if !state.shell.placing_widgets() {
            let (handle, handle_loc) = state.shell.render_navigation_handle(&theme, win_w, win_h);
            push_buffer(
                &mut elements,
                renderer,
                &handle,
                (handle_loc.x, handle_loc.y),
                None,
            );
        }
    }

    // A launching app grows above the outgoing launcher, which otherwise
    // obscures almost its entire entrance. Panels and menus remain in front.
    for group in opening_windows {
        elements.extend(group.into_iter().rev());
    }
    if fullscreen || state.overview.visible() {
        state.shell.dismiss_starting();
    } else {
        let area = state.available_area();
        if let Some(frame) = state.shell.render_starting(&theme, &mut state.fonts, area) {
            push_overlay(&mut elements, renderer, &frame, 1.);
        }
    }

    // Brightness popup, drawn above every other surface.
    let brightness_p = state.shell.brightness_progress();
    state.shell.set_slider_active(matches!(
        state.interaction,
        Interaction::Brightness | Interaction::ShadeBrightness
    ));
    if state.shell.brightness_open || brightness_p > 0.001 {
        let frame = state.shell.render_brightness(
            &theme,
            &mut state.fonts,
            win_w,
            state.brightness,
            brightness_p,
            None,
        );
        push_overlay(&mut elements, renderer, &frame, 1.0);
    }

    // Session menu, drawn above every other surface.
    let power_p = state.shell.power_progress();
    if state.shell.power_open || power_p > 0.001 {
        let frame =
            state
                .shell
                .render_power_menu(&theme, &mut state.fonts, win_w, win_h, power_p, None);
        push_overlay(&mut elements, renderer, &frame, 1.0);
    }

    if state.shell.calendar.open || state.shell.calendar_progress() > 0.001 {
        let frame = state
            .shell
            .render_calendar(&theme, &mut state.fonts, win_w, win_h, None);
        push_overlay(&mut elements, renderer, &frame, 1.0);
    }

    if let Some(frame) = state
        .shell
        .render_app_menu(&theme, &mut state.fonts, win_w, win_h)
    {
        push_overlay(&mut elements, renderer, &frame, 1.);
    }
    if let Some((buffer, loc)) =
        state
            .shell
            .render_banner(&theme, &mut state.fonts, win_w, win_h, state.cursor)
    {
        push_buffer(&mut elements, renderer, &buffer, (loc.x, loc.y), None);
    }
    super::switcher::paint(state, renderer, size, &theme, &mut elements);
    elements
}
