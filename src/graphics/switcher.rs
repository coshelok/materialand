//! Draw switcher chrome once per selection. Thumbnails sample the clients'
//! existing Wayland buffers directly, including the last frame of suspended
//! windows. No screenshot is persisted and a preview never takes focus.
use super::{
    rounded,
    scene::UiElement,
    uploads::{push_buffer, push_layer},
    window_transform::transform,
    windows::WindowElement,
};
use crate::{
    desktop::State,
    shell::{LayerFrame, SwitchItem, SwitchLayout},
    theme::Theme,
};
use smithay::{
    backend::renderer::{
        element::{surface::render_elements_from_surface_tree, Kind},
        gles::GlesRenderer,
    },
    utils::{Physical, Size},
    wayland::seat::WaylandFocus,
};

pub(super) fn paint(
    state: &mut State,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    theme: &Theme,
    elements: &mut Vec<UiElement>,
) {
    let Some(switcher) = &state.switcher else {
        return;
    };
    let layout = switcher.layout(state.display.size);
    let hover = switcher.hover;
    let items = switcher.windows[layout.visible()]
        .iter()
        .map(|w| SwitchItem {
            meta: state.window_meta(w),
            minimized: state.window_props(w).minimized,
        })
        .collect::<Vec<_>>();
    let key = layout.key(theme, &items, hover);
    let scrim = LayerFrame {
        rounded: None,
        source: None,
        buffer: state.shell.scrim_buffer(theme),
        loc: (0., 0.).into(),
        size: Some(size.to_logical(1)),
    };
    push_layer(elements, renderer, &scrim, Some(0.25), None);
    let switcher = state.switcher.as_mut().expect("visible switcher");
    if switcher.cache.as_ref().is_none_or(|(k, _)| *k != key) {
        let surface = state
            .shell
            .paint_switcher(&mut state.fonts, theme, layout, &items, hover);
        switcher.cache = Some((key, surface.to_memory_buffer()));
    }
    let (_, panel) = switcher.cache.as_ref().expect("cached switcher");
    push_buffer(
        elements,
        renderer,
        panel,
        (f64::from(layout.panel.x), f64::from(layout.panel.y)),
        None,
    );
    let shader = rounded::program(renderer);
    for index in layout.visible() {
        let Some(area) = layout.preview(index) else {
            continue;
        };
        let window = &switcher.windows[index];
        let Some(surface) = window.wl_surface() else {
            continue;
        };
        let geometry = window.geometry();
        let pose = SwitchLayout::fit(geometry.size.w, geometry.size.h, area);
        let origin = (-geometry.loc.x, -geometry.loc.y);
        // Only the toplevel and its subsurfaces belong in a thumbnail. Menus
        // and tooltips outside the client do not cover the adjacent cards.
        let group: Vec<WindowElement> = render_elements_from_surface_tree(
            renderer,
            &surface,
            origin,
            1.,
            1.,
            Kind::Unspecified,
        );
        for el in group.into_iter().rev() {
            elements.push(UiElement::Rounded(rounded::RoundedElement::new(
                transform(el, pose),
                shader.clone(),
                pose.target,
                14.,
                size,
            )));
        }
    }
}
