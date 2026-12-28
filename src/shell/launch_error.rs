//! Transient, non-focusable launch feedback. Details stay in the notification shade.
use super::*;
use std::time::{Duration, Instant};

const HEIGHT: f32 = 76.;
const MARGIN: f32 = 16.;

pub(super) struct LaunchError {
    summary: String,
    detail: String,
    expires: Instant,
    cache: LayerCache,
}

impl Shell {
    pub fn show_launch_error(&mut self, notice: &crate::notifications::Notice) {
        self.launch_error = Some(LaunchError {
            summary: notice.summary.clone(),
            detail: notice.body.clone(),
            expires: Instant::now() + Duration::from_secs(5),
            cache: LayerCache::default(),
        });
    }

    pub fn expire_launch_error(&mut self, now: Instant) -> bool {
        if self.launch_error.as_ref().is_some_and(|error| {
            self.notifications.quiet
                || (self.quick_settings_open && self.notifications_open)
                || now >= error.expires
        }) {
            self.launch_error = None;
            return true;
        }
        false
    }

    pub fn render_launch_error(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        cursor: Point<f64, Logical>,
    ) -> Option<(MemoryRenderBuffer, Point<f64, Logical>)> {
        let error = self.launch_error.as_mut()?;
        let width = (w - 2. * MARGIN).clamp(1., 440.).floor();
        // Keep the pointer target unobscured. A compact display without room
        // for either position can still show the full notice in the shade.
        let mut rect = RectF {
            x: ((w - width) / 2.).round(),
            y: h - bottom_inset() - MARGIN - HEIGHT,
            w: width,
            h: HEIGHT,
        };
        let top = top_inset() + MARGIN;
        if width < 160. || rect.y < top {
            return None;
        }
        if rect.contains(cursor) {
            rect.y = top;
            if rect.contains(cursor) {
                return None;
            }
        }
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .i32(width as i32)
            .finish();
        if !error.cache.select(key) {
            let mut surface = Surface::new(width as u32, HEIGHT as u32);
            surface.fill_round_rect(0., 0., width, HEIGHT, 22., theme.inverse_surface);
            surface.circle(38., HEIGHT / 2., 20., theme.error_container);
            fonts.draw_icon_centered(
                &mut surface,
                38.,
                HEIGHT / 2.,
                "error_outline",
                24.,
                theme.on_error_container,
            );
            for (text, style, y) in [
                (&error.summary, TextStyle::title_medium(), 14.),
                (&error.detail, TextStyle::body_medium(), 42.),
            ] {
                let fitted = fit_text(fonts, style, text, width - 90.);
                fonts.draw_text_role(
                    &mut surface,
                    72.,
                    y,
                    style,
                    &fitted,
                    theme.inverse_on_surface,
                );
            }
            let buffer = surface.to_memory_buffer();
            error.cache.store(CachedLayer {
                key,
                surface,
                buffer,
            });
        }
        Some((
            error.cache.as_ref()?.buffer.clone(),
            (f64::from(rect.x), f64::from(rect.y)).into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_feedback_avoids_the_cursor_and_expires_without_losing_history() {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        let mut fonts = Fonts::load().unwrap();
        let notice = crate::notifications::Notice {
            summary: "Could not start Maps".into(),
            body: "Program or interpreter not found".into(),
            ..Default::default()
        };
        shell.show_launch_error(&notice);
        shell.notifications.items.push(notice.clone());
        let cursor = (0., 0.).into();
        let (_, loc) = shell
            .render_launch_error(&shell.spec.light(), &mut fonts, 1920., 1080., cursor)
            .unwrap();
        let (_, shifted) = shell
            .render_launch_error(&shell.spec.dark(), &mut fonts, 1920., 1080., loc)
            .unwrap();
        assert!(shifted.y + f64::from(HEIGHT) < loc.y);
        assert!(shell
            .render_launch_error(&shell.spec.dark(), &mut fonts, 120., 100., cursor)
            .is_none());
        let expiry = shell.launch_error.as_ref().unwrap().expires;
        assert!(!shell.expire_launch_error(expiry - Duration::from_secs(1)));
        assert!(shell.expire_launch_error(expiry));
        assert!(shell.launch_error.is_none());
        shell.show_launch_error(&notice);
        shell.notifications.quiet = true;
        assert!(shell.expire_launch_error(Instant::now()));
        assert!(shell.launch_error.is_none());
        assert_eq!(shell.notifications.items, [notice]);
    }
}
