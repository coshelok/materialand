//! One dot per sending application, shared by its shortcuts and taskbar
//! icons. A delivery never invalidates the artwork or the drawer page.
use super::placement::CardPlacement;
use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Dots {
    apps: HashMap<String, Spring>,
    texture: LayerCache,
}

impl Shell {
    pub(super) fn sync_notice_dots(&mut self) {
        let visible = android_mode() && !self.notifications.quiet;
        let mut desktops = HashSet::new();
        let mut names = HashSet::new();
        if visible {
            for n in self
                .notifications
                .items
                .iter()
                .filter(|n| !n.local && n.group_index == 0)
            {
                if n.desktop.is_empty() {
                    names.insert(n.app.to_lowercase());
                } else {
                    desktops.insert(n.desktop.trim_end_matches(".desktop").to_lowercase());
                }
            }
        }
        let states = &mut self.notice_dots.apps;
        for s in states.values_mut() {
            s.set_target(0.);
        }
        if !desktops.is_empty() || !names.is_empty() {
            for app in self.apps.iter().chain(&self.pinned) {
                if app
                    .desktop_app_id()
                    .is_some_and(|id| desktops.contains(&id.to_lowercase()))
                    || (!names.is_empty() && names.contains(&app.name.to_lowercase()))
                {
                    states
                        .entry(app.identity())
                        .or_insert_with(|| {
                            Spring::responsive(0.)
                                .scaled(config::design().motion.notification_speed)
                        })
                        .set_target(1.);
                }
            }
        }
        if self.reduce_motion || !visible {
            self.notice_dots.finish();
        }
    }
}

impl Dots {
    pub(super) fn tick(&mut self, dt: f32) -> bool {
        let mut active = false;
        self.apps.retain(|_, s| {
            active |= !s.settled();
            s.step(dt) || s.target() > 0.
        });
        active
    }

    pub(super) fn retune(&mut self, model: Spring) {
        for s in self.apps.values_mut() {
            s.retune(model);
        }
    }

    pub(super) fn finish(&mut self) {
        self.apps.retain(|_, s| {
            s.finish();
            s.value() > 0.
        });
    }

    pub(super) fn scale(&self, app: &AppEntry) -> Option<f32> {
        if self.apps.is_empty() {
            return None;
        }
        self.apps
            .get(&app.identity())
            .map(Spring::value)
            .filter(|v| *v > 0.02)
    }

    /// The icon is given in its texture's coordinates. Follow the actual
    /// crop through a partially visible page, a press and a drawer reveal.
    pub(super) fn append(
        &mut self,
        pieces: &mut Vec<(LayerFrame, f32)>,
        index: usize,
        icon: RectF,
        scale: f32,
        t: &Theme,
    ) {
        let (layer, alpha) = &pieces[index];
        let (Some(src), Some(size)) = (layer.source, layer.size) else {
            return;
        };
        let side = icon.w * 0.264 * scale.min(1.12);
        let dot = RectF {
            x: icon.x + icon.w * 0.865 - side / 2.,
            y: icon.y + icon.h * 0.135 - side / 2.,
            w: side,
            h: side,
        };
        let placement = CardPlacement {
            source: src,
            target: RectF {
                x: layer.loc.x as f32,
                y: layer.loc.y as f32,
                w: size.w as f32,
                h: size.h as f32,
            },
        };
        let key = t.cache_key();
        if !self.texture.select(key) {
            let mut s = Surface::new(32, 32);
            s.circle(16., 16., 16., t.on_primary_fixed);
            s.circle(16., 16., 12.6, t.primary_fixed);
            self.texture.store(CachedLayer {
                key,
                buffer: s.to_memory_buffer(),
                surface: s,
            });
        }
        let buf = self.texture.as_ref().unwrap().buffer.clone();
        if let Some(mut mark) = LayerFrame::clipped(buf, dot, src, placement) {
            let crop = mark.source.as_mut().unwrap();
            let k = 32. / side;
            *crop = RectF {
                x: crop.x * k,
                y: crop.y * k,
                w: crop.w * k,
                h: crop.h * k,
            };
            pieces.push((mark, *alpha * scale.min(1.)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_notice_dots_follow_desktop_identity_quiet_and_withdrawal() {
        if !config::android_test() {
            return;
        }
        let app = config::settings_app().unwrap();
        let mut shell = Shell::new_pending_icons(vec![app.clone()], ThemeSpec::default());
        let mut snapshot = crate::notifications::Snapshot {
            items: vec![crate::notifications::Notice {
                app: "Renamed".into(),
                desktop: app.desktop_app_id().unwrap().to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        };
        shell.set_notifications(snapshot.clone());
        shell.tick(0.04);
        let appearing = shell.notice_dots.scale(&app).unwrap();
        assert!((0.05..1.).contains(&appearing));
        shell.set_notifications(snapshot.clone());
        assert_eq!(shell.notice_dots.scale(&app), Some(appearing));
        snapshot.quiet = true;
        shell.set_notifications(snapshot.clone());
        assert!(shell.notice_dots.scale(&app).is_none());
        shell.set_reduce_motion(true);
        snapshot.quiet = false;
        shell.set_notifications(snapshot.clone());
        assert_eq!(shell.notice_dots.scale(&app), Some(1.));
        shell.set_notifications(Default::default());
        assert!(shell.notice_dots.apps.is_empty());
    }
}
