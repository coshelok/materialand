//! Recent-app previews use the clients' existing buffers, including minimized ones.
use super::{
    scene::UiElement,
    uploads::{buffer_element, push_buffer},
    window_transform::transform,
    windows::{transform_group, window_group, WindowElement},
};
use crate::desktop::{split::Side, State};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Physical, Rectangle, Size},
};
pub(super) fn paint(
    state: &mut State,
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    theme: crate::theme::Theme,
) -> Vec<UiElement> {
    let mut back_to_front = Vec::new();
    let t = state.overview.progress();
    state.shell.begin_frame();
    let w = size.w as f32;
    let h = size.h as f32;
    let windows: Vec<_> = state
        .overview
        .items
        .iter()
        .map(|item| item.window.clone())
        .collect();
    let card_size = state.overview.card_size(w, h);
    let layer = crate::shell::LayerFrame {
        rounded: None,
        source: None,
        buffer: state.shell.scrim_buffer(&theme),
        loc: (0.0, 0.0).into(),
        size: Some((size.w, size.h).into()),
    };
    super::uploads::push_layer(
        &mut back_to_front,
        renderer,
        &layer,
        Some(t * crate::config::design().overview.scrim_alpha),
        None,
    );
    state.shell.retain_overview_cards(&windows);
    let android = crate::shell::android_mode();
    let grid = state.overview.task_grid(w, h).is_some();
    let split = state.overview.visible_split_choice();
    if !android {
        let label = state.overview.notice.clone().unwrap_or_else(|| {
            if let Some(choice) = &state.overview.pending_split {
                if windows.len() < 2 {
                    "Open another window to split the screen".into()
                } else {
                    match choice.side {
                        Side::Left => "Choose a window for the right side".into(),
                        Side::Right => "Choose a window for the left side".into(),
                    }
                }
            } else if !state.overview.has_cards() {
                "No recent apps".into()
            } else {
                String::new()
            }
        });
        let header = state
            .shell
            .overview_header(&theme, &mut state.fonts, w, &label);
        push_buffer(&mut back_to_front, renderer, &header, (0.0, 0.0), Some(t));
    }
    for i in state.overview_order() {
        let window = &windows[i];
        let geom = window.geometry();
        let loc = state
            .windows
            .space
            .element_location(window)
            .or(state.window_props(window).minimized_location)
            .unwrap_or_default();
        let pose = state.overview_pose(w, h, i);
        let target = pose.visible_rect();
        let radius = pose.clip.map_or(0., |clip| clip.radius);
        if android {
            let offscreen =
                target.right() <= 0. || target.x >= w || target.bottom() <= 0. || target.y >= h;
            if !offscreen {
                if grid && windows.len() > 1 && state.overview.selected == i {
                    let focused = crate::shell::RectF {
                        x: target.x - 3.,
                        y: target.y - 3.,
                        w: target.w + 6.,
                        h: target.h + 6.,
                    };
                    let ring = state
                        .shell
                        .recent_background(&theme, focused, radius + 3., true);
                    let opacity = crate::motion::smooth_opacity(3. * t - 2.) * pose.alpha;
                    super::uploads::push_layer(
                        &mut back_to_front,
                        renderer,
                        &ring,
                        Some(opacity),
                        None,
                    );
                }
                let background = state.shell.recent_background(&theme, target, radius, false);
                super::uploads::push_layer(
                    &mut back_to_front,
                    renderer,
                    &background,
                    // A faded card must not leave a solid backing behind.
                    Some(t.min(pose.alpha)),
                    None,
                );
            } else if !state.shell.awaiting_window_frame(window) {
                continue;
            }
            // Even an offscreen client needs its first buffered group submitted
            // once. Otherwise a waiting entrance keeps requesting redraws.
        } else {
            let chrome = state.overview_chrome_pose(w, h, i);
            let meta = state.window_meta(window);
            let side = state
                .overview
                .pending_split
                .as_ref()
                .filter(|c| &c.window == window)
                .map(|c| c.side);
            let buffer = state.shell.overview_card(
                window,
                &theme,
                &mut state.fonts,
                &meta,
                card_size,
                side,
                i == state.overview.selected,
            );
            if let Some(element) = buffer_element(renderer, &buffer, (0., 0.), Some(chrome.alpha)) {
                back_to_front.push(UiElement::Window(transform(
                    WindowElement::Memory(element),
                    chrome,
                )));
            }
        }
        let group = window_group(
            state,
            renderer,
            window,
            Rectangle::new(loc, geom.size),
            pose.alpha,
            theme,
        );
        if !group.is_empty() {
            state.shell.window_frame_built(window);
        }
        back_to_front.extend(
            transform_group(renderer, group, pose, size)
                .into_iter()
                .rev(),
        );
        if android && split.is_none() && target.right() > 0. && target.x < w {
            if let Some(rect) = crate::desktop::overview::Carousel::badge(target) {
                let pressed = state.overview.pressed.is_some_and(|hit| {
                    hit.index == i
                        && hit.action == crate::desktop::overview::OverviewAction::Options
                });
                let meta = state.window_meta(window);
                let button = state.shell.task_badge(
                    &theme,
                    &mut state.fonts,
                    window,
                    &meta,
                    rect,
                    crate::shell::TaskBadge {
                        focused: state.overview.selected == i,
                        pressed,
                        minimized: state.overview.items[i].minimized,
                    },
                );
                let alpha = crate::motion::smooth_opacity(2. * t - 0.65) * pose.alpha;
                super::uploads::push_layer(
                    &mut back_to_front,
                    renderer,
                    &button,
                    Some(alpha),
                    None,
                );
            }
        }
    }
    if android {
        let app = if split.is_some() || state.overview.notice.is_some() {
            windows
                .get(state.overview.selected)
                .map(|window| state.window_meta(window))
        } else {
            None
        };
        let (index, count) = state.overview.recent_count();
        let info = crate::shell::RecentInfo {
            app: app.as_ref(),
            pressed: state.overview.pressed.map(|hit| hit.action),
            index,
            count,
            split,
            notice: state.overview.notice.as_deref(),
        };
        let mut layout = crate::desktop::overview::Carousel::new(w, h);
        if count > 0 && grid {
            layout = layout.for_grid();
        }
        let controls = state
            .shell
            .recent_controls(&theme, &mut state.fonts, layout, info);
        super::uploads::push_overlay(
            &mut back_to_front,
            renderer,
            &controls,
            crate::motion::smooth_opacity(t),
        );
    }
    state.shell.end_frame();
    back_to_front
}

#[cfg(test)]
mod tests {
    use crate::{desktop::overview::interpolate_frame, shell::RectF};

    #[test]
    fn morph_keeps_native_geometry_aspect_ratio_and_the_spring_rebound() {
        let source = RectF {
            x: 80.0,
            y: 120.0,
            w: 1200.0,
            h: 800.0,
        };
        let preview = RectF {
            x: 500.0,
            y: 300.0,
            w: 420.0,
            h: 280.0,
        };
        let start = interpolate_frame(source, preview, 0.0);
        assert_eq!(
            (start.x, start.y, start.w, start.h),
            (80.0, 120.0, 1200.0, 800.0)
        );
        for t in [-0.03, 0.0, 0.2, 0.8, 1.0, 1.03] {
            let frame = interpolate_frame(source, preview, t);
            assert!((frame.w / frame.h - 1.5).abs() < 0.001);
        }
        let overshoot = interpolate_frame(source, preview, 1.03);
        assert!(overshoot.w < preview.w && overshoot.x > preview.x);
        let end = interpolate_frame(source, preview, 1.0);
        assert_eq!((end.x, end.y, end.w, end.h), (500.0, 300.0, 420.0, 280.0));
    }
}
