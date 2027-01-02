//! Renderer-independent scene assembly. The returned list is front-to-back.
use super::{
    chrome,
    layers::Layers,
    uploads::{push_buffer, push_overlay},
    windows,
};
use crate::desktop::State;
use smithay::backend::renderer::element::utils::{RelocateRenderElement, RescaleRenderElement};
use smithay::{
    backend::renderer::{element::surface::WaylandSurfaceRenderElement, gles::GlesRenderer},
    utils::{Physical, Size},
};
smithay::render_elements! { pub UiElement<=GlesRenderer>; Memory=super::uploads::ShellElement, Wl=WaylandSurfaceRenderElement<GlesRenderer>, Window=RelocateRenderElement<RescaleRenderElement<windows::WindowElement>>, Rounded=super::rounded::RoundedElement<RelocateRenderElement<RescaleRenderElement<windows::WindowElement>>>, }
pub fn build_ui(
    state: &mut State,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
) -> Vec<UiElement> {
    let theme = state.theme;
    let mut scene = Layers::new();
    let mut background = Vec::new();
    state
        .shell
        .render_wallpaper(&theme, size.w as u32, size.h as u32);
    let panels = state
        .shell
        .quick_settings_progress()
        .max(state.shell.launcher_progress());
    let recents = state.overview.progress();
    let depth = crate::motion::smooth_opacity(panels.max(recents));
    let art = state.shell.backdrop(size.w, size.h, depth, false);
    push_overlay(&mut background, renderer, &art, 1.);
    if recents > 0.001 && crate::shell::android_mode() {
        let blur = state.shell.backdrop(size.w, size.h, depth, true);
        push_overlay(
            &mut background,
            renderer,
            &blur,
            crate::motion::smooth_opacity(recents),
        );
    }
    for element in background {
        scene.single(element);
    }
    let home_alpha =
        state.shell.shade_background_visibility() * (1. - state.overview.progress().clamp(0., 1.));
    if home_alpha > 0.001 {
        let frame = state
            .shell
            .render_home(&theme, &mut state.fonts, size.w as f32, size.h as f32);
        let mut home = Vec::new();
        push_overlay(&mut home, renderer, &frame, home_alpha);
        for element in home {
            scene.single(element);
        }
    }
    let opening_windows = if state.overview.visible() {
        for element in super::overview::paint(state, renderer, size, theme) {
            scene.single(element);
        }
        Vec::new()
    } else {
        windows::paint(state, renderer, &mut scene, theme)
    };
    if panels > 0.001 && crate::shell::android_mode() {
        // Crossfade above clients. Avoid copying or sampling their contents.
        let mut veil = Vec::new();
        let blur = state.shell.backdrop(size.w, size.h, depth, true);
        let opacity = crate::motion::smooth_opacity(
            (state.shell.quick_settings_progress() * 2.25)
                .max(state.shell.launcher_progress() * 1.65),
        );
        push_overlay(&mut veil, renderer, &blur, opacity);
        for element in veil {
            scene.single(element);
        }
    }
    for element in chrome::paint(state, renderer, size, theme, opening_windows) {
        scene.single(element);
    }
    if let Some(drag) = state.shortcut_drag.as_ref().filter(|drag| drag.active) {
        let (buffer, loc) =
            state
                .shell
                .render_shortcut_drag(&theme, &mut state.fonts, &drag.app, state.cursor);
        let mut elements = Vec::new();
        push_buffer(&mut elements, renderer, &buffer, (loc.x, loc.y), Some(0.94));
        for element in elements {
            scene.single(element);
        }
    }
    if state.shell.editing_widgets() {
        let frame = state.shell.render_widget_editor(
            &theme,
            &mut state.fonts,
            size.w as f32,
            size.h as f32,
        );
        let mut items = Vec::new();
        push_overlay(&mut items, renderer, &frame, 1.);
        for item in items {
            scene.single(item);
        }
    }
    scene.group(super::cursor::paint(state, renderer, &theme));
    scene.finish()
}
pub use super::presentation::send_frames_all;
