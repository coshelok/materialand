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
    let (buffer, loc) = state
        .shell
        .render_wallpaper(&theme, size.w as u32, size.h as u32);
    push_buffer(&mut background, renderer, &buffer, (loc.x, loc.y), None);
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
    scene.group(super::cursor::paint(state, renderer, &theme));
    scene.finish()
}
pub use super::presentation::send_frames_all;
