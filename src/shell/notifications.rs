//! Notification cards and footer share geometry with scrolling and input.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationHit {
    Clear,
    Quiet,
    Preferences,
    Body(u32),
    Group(u32),
    Invoke(u32, u64, Option<usize>),
    More(u32),
    Dismiss(u32),
}
impl NotificationHit {
    pub fn card(self) -> Option<u32> {
        match self {
            Self::Body(id)
            | Self::Dismiss(id)
            | Self::More(id)
            | Self::Group(id)
            | Self::Invoke(id, _, _) => Some(id),
            Self::Clear | Self::Quiet | Self::Preferences => None,
        }
    }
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
    let w = (rect.w * 0.39).clamp(1., 152.);
    RectF {
        x: rect.right() - w - 16.,
        y: rect.bottom() - 72.,
        w,
        h: 56.,
    }
}
fn quiet_button(rect: RectF) -> RectF {
    let clear = clear_button(rect);
    RectF {
        x: rect.x + 16.,
        w: (clear.x - rect.x - 24.).clamp(1., 210.),
        ..clear
    }
}
fn action_button(width: f32, count: usize, i: usize) -> RectF {
    let more = if count > 2 { 44. } else { 0. };
    let w = ((width - 32. - more - 8.) / count.clamp(1, 2) as f32).max(1.);
    if i == 2 {
        RectF {
            x: width - 56.,
            y: 124.,
            w: 40.,
            h: 40.,
        }
    } else {
        RectF {
            x: 16. + i as f32 * (w + 8.),
            y: 124.,
            w,
            h: 40.,
        }
    }
}
pub(super) fn stride(actions: usize) -> f32 {
    notification_stride() + if actions == 0 { 0. } else { 44. }
}

impl Shell {
    pub fn set_notifications(&mut self, snapshot: crate::notifications::Snapshot) {
        let spring = &mut self.switches[quick_action_index(QuickAction::Quiet)];
        spring.set_target(if snapshot.quiet { 1. } else { 0. });
        if self.reduce_motion {
            spring.finish();
        }
        self.notifications = snapshot;
    }

    pub fn notification_scroll_max(&self, w: f32, h: f32) -> f32 {
        (notification_top(w)
            + self.media_height()
            + self
                .notifications
                .items
                .iter()
                .map(|n| stride(n.actions.len()))
                .sum::<f32>()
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
            if quiet_button(rect).contains_rounded(pos, 28.) {
                return Some(if android_mode() {
                    NotificationHit::Preferences
                } else {
                    NotificationHit::Quiet
                });
            }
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
        let pad = config::design().quick_settings.padding;
        let width = rect.w - 2. * pad;
        let x = pos.x as f32 - rect.x - pad;
        let mut row_y = y + scroll - self.media_height();
        if row_y < 0. {
            return None;
        }
        if x < 0. || x > width {
            return None;
        }
        for n in self.notifications.items.iter().rev() {
            let count = n.actions.len();
            let step = stride(count);
            if row_y >= step {
                row_y -= step;
                continue;
            }
            if row_y >= step - material::CARD_GAP {
                return None;
            }
            if x > width - 64. && row_y < 72. {
                return Some(NotificationHit::Dismiss(n.id));
            }
            if n.group_size > 1 && row_y < 52. {
                return Some(NotificationHit::Group(n.id));
            }
            if count > 0 && row_y >= 116. {
                let p = (x as f64, row_y as f64).into();
                if count > 2 && action_button(width, count, 2).contains_rounded(p, 20.) {
                    return Some(NotificationHit::More(n.id));
                }
                return (0..2)
                    .find(|&i| {
                        i + n.action_offset < count
                            && action_button(width, count, i).contains_rounded(p, 20.)
                    })
                    .map(|i| {
                        NotificationHit::Invoke(n.id, n.generation, Some(n.action_offset + i))
                    });
            }
            if android_mode() && !n.default_action {
                return Some(NotificationHit::Body(n.id));
            }
            return n
                .default_action
                .then_some(NotificationHit::Invoke(n.id, n.generation, None));
        }
        None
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
            if android_mode() {
                notification_top(rect.w)
            } else {
                quick_tiles_top()
            },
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
        let quiet = !android_mode() && self.notifications.quiet;
        let button = quiet_button(rect);
        let x = pad + button.x - rect.x;
        let y = pad + button.y - rect.y;
        let on = if quiet {
            theme.on_primary
        } else {
            theme.on_surface
        };
        layer.fill_round_rect(
            x,
            y,
            button.w,
            button.h,
            28.,
            if quiet {
                theme.primary
            } else {
                theme.surface_container_high
            },
        );
        fonts.draw_icon_centered(
            layer,
            x + 26.,
            y + 28.,
            if android_mode() {
                "tune"
            } else if quiet {
                "notifications_paused"
            } else {
                "notifications_none"
            },
            22.,
            on,
        );
        let label = if android_mode() {
            ui("Manage", "Настроить")
        } else if button.w < 168. {
            if quiet {
                ui("DND on", "Тихо")
            } else {
                ui("DND off", "Со звуком")
            }
        } else if quiet {
            ui("Do not disturb · On", "Тишина включена")
        } else {
            ui("Do not disturb", "Не беспокоить")
        };
        let label = fit_text(fonts, material::label(), label, (button.w - 54.).max(1.));
        fonts.draw_text_centered(
            layer,
            (x + button.w / 2. + 16., y + 28.),
            material::label(),
            &label,
            on,
        );
        if !self.notifications.items.is_empty() {
            let button = clear_button(rect);
            let x = pad + button.x - rect.x;
            layer.fill_round_rect(x, y, button.w, button.h, 28., theme.surface_container_high);
            fonts.draw_text_centered(
                layer,
                (x + button.w / 2., y + 28.),
                material::label(),
                ui("Clear all", "Очистить всё"),
                theme.on_surface,
            );
        } else if self.player.is_none() {
            let text = if self.notifications.available {
                ui("No notifications", "Нет уведомлений")
            } else {
                self.notifications.error.as_deref().unwrap_or(ui(
                    "Notification service unavailable",
                    "Уведомления недоступны",
                ))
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
        let mut next = pad + top - scroll;
        if self.player.is_some() {
            let r = self.player_rect(
                RectF {
                    x: pad,
                    y: pad,
                    ..rect
                },
                top,
                scroll,
            );
            self.paint_player(&mut body, fonts, theme, r);
            next += self.media_height();
        }
        for notice in self.notifications.items.iter().rev() {
            let x = pad + d.padding;
            let y = next;
            let count = notice.actions.len();
            let step = stride(count);
            next += step;
            if next <= pad + top {
                continue;
            }
            if y >= pad + rect.h - footer {
                break;
            }
            let width = rect.w - 2.0 * d.padding;
            body.fill_round_rect(
                x,
                y,
                width,
                step - material::CARD_GAP,
                material::CARD_RADIUS,
                if android_mode() && !theme.is_dark {
                    theme.surface_container_lowest
                } else if android_mode() {
                    theme.surface_container_high
                } else {
                    theme.surface_container
                },
            );
            if !android_mode() {
                body.circle(x + 36.0, y + 32.0, 16.0, theme.secondary_container);
            }
            let key = self
                .window_app(&notice.app)
                .map(|app| app.icon.as_str())
                .filter(|key| !key.is_empty())
                .unwrap_or(&notice.app);
            let center = (x + 36.0, y + 32.0);
            if android_mode() {
                self.adaptive_icon(&mut body, fonts, theme, key, center, 34.);
            } else if !self.app_icon(key).paint(&mut body, center, 24.0) {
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
            let grouped = notice.group_size > 1;
            if grouped {
                let badge_x = x + width - 128.;
                body.fill_round_rect(badge_x, y + 16., 64., 32., 16., theme.secondary_container);
                fonts.draw_text_centered(
                    &mut body,
                    (badge_x + 20., y + 32.),
                    material::label(),
                    &notice.group_size.to_string(),
                    theme.on_secondary_container,
                );
                fonts.draw_icon_centered(
                    &mut body,
                    badge_x + 46.,
                    y + 32.,
                    if notice.collapsed {
                        "expand_more"
                    } else {
                        "expand_less"
                    },
                    20.,
                    theme.on_secondary_container,
                );
            }
            let header_width = width - if grouped { 196. } else { 120. };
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
                let text_width = if offset == 22. {
                    header_width
                } else if offset == 54. {
                    width - 92.
                } else {
                    width - 56.
                };
                let text = fit_text(fonts, style, &text.replace('\n', " "), text_width.max(1.));
                fonts.draw_text_role(
                    &mut body,
                    x + if offset == 22.0 { 60.0 } else { 28.0 },
                    y + offset,
                    style,
                    &text,
                    color,
                );
            }
            for (i, (_, label)) in notice
                .actions
                .iter()
                .skip(notice.action_offset)
                .take(2)
                .enumerate()
            {
                let r = action_button(width, count, i);
                body.fill_round_rect(x + r.x, y + r.y, r.w, r.h, 20., theme.secondary_container);
                let label = fit_text(fonts, material::label(), label, (r.w - 16.).max(1.));
                fonts.draw_text_centered(
                    &mut body,
                    (x + r.x + r.w / 2., y + r.y + 20.),
                    material::label(),
                    &label,
                    theme.on_secondary_container,
                );
            }
            if count > 2 {
                let r = action_button(width, count, 2);
                fonts.draw_icon_centered(
                    &mut body,
                    x + r.x + 20.,
                    y + r.y + 20.,
                    "more_horiz",
                    24.,
                    theme.primary,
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
    fn demo() -> Shell {
        let mut shell = Shell::new(vec![], ThemeSpec::default());
        shell
            .notifications
            .items
            .push(crate::notifications::Notice {
                id: 9,
                generation: 3,
                default_action: true,
                group_size: 4,
                app: "Messages".into(),
                summary: "Mira".into(),
                body: "Are we still meeting at seven?".into(),
                actions: ["Reply", "Mark as read", "Mute"]
                    .into_iter()
                    .map(|s| (s.into(), s.into()))
                    .collect(),
                ..Default::default()
            });
        shell.player = Some(crate::system::media::Player {
            title: "Summer Night".into(),
            artist: "Ember".into(),
            enabled: [true; 3],
            playing: true,
            ..Default::default()
        });
        shell
    }
    #[test]
    fn grouped_notification_hits_follow_the_player_and_respect_action_pages() {
        let mut shell = demo();
        let (w, h) = (1920., 1080.);
        let panel = notification_panel(w, h);
        let pad = config::design().quick_settings.padding;
        let y = panel.y + notification_top(w) + shell.media_height();
        let x = panel.x + pad;
        let hit = |s: &Shell, dx: f32, dy: f32| {
            s.notification_hit(w, h, (f64::from(x + dx), f64::from(y + dy)).into())
        };
        assert_eq!(hit(&shell, 80., 30.), Some(NotificationHit::Group(9)));
        assert_eq!(
            hit(&shell, 80., 75.),
            Some(NotificationHit::Invoke(9, 3, None))
        );
        assert_eq!(
            hit(&shell, 60., 144.),
            Some(NotificationHit::Invoke(9, 3, Some(0)))
        );
        assert_eq!(
            hit(&shell, panel.w - 2. * pad - 36., 144.),
            Some(NotificationHit::More(9))
        );
        shell.notifications.items[0].action_offset = 2;
        assert_eq!(
            hit(&shell, 60., 144.),
            Some(NotificationHit::Invoke(9, 3, Some(2)))
        );
        assert_eq!(
            hit(&shell, 60., panel.bottom() - y - 44.),
            Some(NotificationHit::Quiet)
        );
    }
    #[test]
    #[ignore = "writes notification controls preview"]
    fn write_notification_controls_preview() {
        let shell = demo();
        let theme = ThemeSpec::default().light();
        let mut fonts = Fonts::load().unwrap();
        let mut layer = Surface::new(464, 392);
        layer.pixmap.fill(theme.surface);
        shell.paint_notification_content(
            &mut layer,
            &mut fonts,
            &theme,
            RectF {
                x: 0.,
                y: 0.,
                w: 464.,
                h: 392.,
            },
            0.,
            8.,
            0.,
        );
        std::fs::create_dir_all("target/visual-audit").unwrap();
        layer
            .pixmap
            .save_png("target/visual-audit/notification-controls.png")
            .unwrap();
    }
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
                    ..Default::default()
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
