//! Notification cards and footer share geometry with scrolling and input.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationHit {
    Clear,
    Dismiss(u32),
}
pub fn notification_stride() -> f32 {
    notification_height() + material::CARD_GAP
}
fn notification_height() -> f32 {
    136.0
}
pub(super) fn notification_footer_height() -> f32 {
    80.0
}
fn clear_button(rect: RectF) -> RectF {
    RectF {
        x: rect.right() - 180.0,
        y: rect.bottom() - 72.0,
        w: 152.0,
        h: 56.0,
    }
}
impl Shell {
    pub fn notification_scroll_max(&self, w: f32, h: f32) -> f32 {
        (notification_top(w)
            + self.notifications.items.len() as f32 * notification_stride()
            + notification_footer_height()
            - notification_panel(w, h).h)
            .max(0.0)
    }
    pub fn notification_hit(
        &self,
        w: f32,
        h: f32,
        pos: Point<f64, Logical>,
    ) -> Option<NotificationHit> {
        let rect = notification_panel(w, h);
        if !rect.contains(pos) {
            return None;
        }
        let footer = notification_footer_height();
        if pos.y as f32 >= rect.bottom() - footer {
            return (!self.notifications.items.is_empty()
                && clear_button(rect).contains_rounded(pos, 28.0))
            .then_some(NotificationHit::Clear);
        }
        let y = pos.y as f32 - rect.y - notification_top(w);
        if y < 0.0 {
            return None;
        }
        let scroll = if shade_split(w) {
            self.notice_scroll.value()
        } else {
            self.shade_scroll
        };
        let index = ((y + scroll) / notification_stride()).floor() as usize;
        let notice = self.notifications.items.iter().rev().nth(index)?;
        let row_y = (y + scroll) % notification_stride();
        (row_y < notification_height()
            && pos.x as f32 > rect.right() - config::design().quick_settings.padding - 64.0)
            .then_some(NotificationHit::Dismiss(notice.id))
    }
    pub(super) fn paint_notifications(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        rect: RectF,
        pad: f32,
    ) {
        self.paint_notification_content(
            layer,
            fonts,
            theme,
            rect,
            pad,
            quick_tiles_top(),
            self.shade_scroll,
        );
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_notification_content(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        rect: RectF,
        pad: f32,
        top: f32,
        scroll: f32,
    ) {
        let d = &config::design().quick_settings;
        let footer = notification_footer_height();
        if !self.notifications.items.is_empty() {
            let button = clear_button(rect);
            let x = pad + button.x - rect.x;
            let y = pad + button.y - rect.y;
            layer.fill_round_rect(x, y, 152.0, 56.0, 28.0, theme.surface_container_high);
            fonts.draw_text_centered(
                layer,
                (x + 76.0, y + 28.0),
                TextStyle {
                    size: 18.0,
                    line_height: 24.0,
                    ..TextStyle::label_large()
                },
                "Clear all",
                theme.on_surface,
            );
        } else {
            let text = if self.notifications.available {
                "No notifications"
            } else {
                self.notifications
                    .error
                    .as_deref()
                    .unwrap_or("Notification service unavailable")
            };
            let text = fit_text(
                fonts,
                TextStyle::body_large(),
                text,
                rect.w - 2.0 * d.padding,
            );
            fonts.draw_text_centered(
                layer,
                (pad + rect.w / 2.0, pad + rect.h / 2.0),
                TextStyle::body_large(),
                &text,
                theme.on_surface_variant,
            );
        }
        let mut body = Surface::new(layer.pixmap.width(), layer.pixmap.height());
        for (i, notice) in self.notifications.items.iter().rev().enumerate() {
            let x = pad + d.padding;
            let y = pad + top + i as f32 * notification_stride() - scroll;
            let width = rect.w - 2.0 * d.padding;
            body.fill_round_rect(
                x,
                y,
                width,
                notification_height(),
                material::CARD_RADIUS,
                theme.surface_container,
            );
            body.circle(x + 36.0, y + 32.0, 16.0, theme.secondary_container);
            let key = self
                .window_app(&notice.app)
                .map(|app| app.icon.as_str())
                .filter(|key| !key.is_empty())
                .unwrap_or(&notice.app);
            let center = (x + 36.0, y + 32.0);
            if !self.app_icon(key).paint(&mut body, center, 24.0) {
                let glyph = config::icon_for_key(key);
                fonts.draw_icon_centered(
                    &mut body,
                    center.0,
                    center.1,
                    if glyph == "apps" {
                        "notifications"
                    } else {
                        glyph
                    },
                    20.0,
                    theme.on_secondary_container,
                );
            }
            let text_width = (width - 120.0).max(1.0);
            for (text, style, offset, color) in [
                (
                    notice.app.as_str(),
                    material::label(),
                    22.0,
                    theme.on_surface_variant,
                ),
                (
                    notice.summary.as_str(),
                    material::title(),
                    54.0,
                    theme.on_surface,
                ),
                (
                    notice.body.as_str(),
                    material::body(),
                    86.0,
                    theme.on_surface_variant,
                ),
            ] {
                let text = fit_text(fonts, style, &text.replace('\n', " "), text_width);
                fonts.draw_text_role(
                    &mut body,
                    x + if offset == 22.0 { 60.0 } else { 28.0 },
                    y + offset,
                    style,
                    &text,
                    color,
                );
            }
            fonts.draw_icon_centered(
                &mut body,
                x + width - 32.0,
                y + 32.0,
                "close",
                22.0,
                theme.on_surface_variant,
            );
        }
        let viewport = round_rect_path(
            pad,
            pad + top,
            rect.w,
            (rect.h - top - footer).max(1.0),
            0.0,
        );
        layer.blit(&body, SkTransform::identity(), 1.0, Some(&viewport));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrolling_dismisses_the_visible_notification_and_never_a_header_row() {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        shell.notifications = crate::notifications::Snapshot {
            available: true,
            items: (1..=8)
                .map(|id| crate::notifications::Notice {
                    id,
                    app: "App".into(),
                    summary: "Message".into(),
                    body: "Body".into(),
                })
                .collect(),
            ..Default::default()
        };
        shell.notice_scroll.snap(2.0 * notification_stride());
        let (w, h) = (1920.0, 1080.0);
        let rect = notification_panel(w, h);
        let header = config::design().power.row_height;
        let x = rect.right() - config::design().quick_settings.padding - header / 2.0;
        let y = rect.y + notification_top(w) + notification_height() / 2.0;
        assert_eq!(
            shell.notification_hit(w, h, (f64::from(x), f64::from(y)).into()),
            Some(NotificationHit::Dismiss(6))
        );
        assert_eq!(
            shell.notification_hit(w, h, (f64::from(x), f64::from(rect.bottom() - 40.0)).into()),
            Some(NotificationHit::Clear)
        );
        assert_eq!(
            shell.notification_hit(
                w,
                h,
                (f64::from(x), f64::from(rect.y + notification_top(w) - 10.0)).into()
            ),
            None
        );
        assert!(shell.notification_scroll_max(w, h) > shell.notice_scroll.value());
    }
}
