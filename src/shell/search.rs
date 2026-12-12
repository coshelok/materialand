//! The empty drawer is app-only. Search results use typed targets, never title strings as commands.
use super::*;
use crate::{app::settings::TARGETS, desktop::State};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchItem {
    App(usize),
    Window(usize),
    Setting(usize),
}

impl State {
    pub fn sync_search_windows(&mut self, items: &Rc<[DockItem]>) -> bool {
        if !self.shell.launcher_open
            || self
                .shell
                .search_source
                .as_ref()
                .is_some_and(|previous| previous.ptr_eq(&Rc::downgrade(items)))
        {
            return false;
        }
        let mut windows = items
            .iter()
            .filter_map(|item| {
                let DockItem::Focus { window, .. } = item else {
                    return None;
                };
                let meta = self.window_meta(window);
                let name = if meta.title.trim().is_empty() {
                    meta.app_id
                } else {
                    meta.title
                };
                Some((window.clone(), name))
            })
            .collect::<Vec<_>>();
        windows.sort_by_cached_key(|(win, _)| {
            std::cmp::Reverse(self.windows.recent.iter().rposition(|w| w == win))
        });
        self.shell.search_source = Some(Rc::downgrade(items));
        if self.shell.search_windows == windows {
            return false;
        }
        self.shell.search_windows = windows;
        if self.shell.launcher_query.is_empty() {
            return false;
        }
        self.shell.launcher_selection = None;
        self.shell.filtered.take();
        self.shell.press_launch = None;
        self.shell
            .press
            .retain(|key, _| !matches!(key, PressKey::Launcher(_)));
        true
    }
}

fn rank(name: &str, q: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if name == q {
        Some(0)
    } else if name.starts_with(q) {
        Some(1)
    } else if name.contains(q) {
        Some(2)
    } else {
        None
    }
}

impl Shell {
    pub fn select_result(&mut self, w: f32, h: f32, delta: isize) {
        let Some(last) = self.search_results().len().checked_sub(1) else {
            return;
        };
        let slot = self
            .launcher_selection
            .unwrap_or(0)
            .saturating_add_signed(delta)
            .min(last);
        let viewport = launcher_viewport(w, h);
        let (_, top) = launcher_tile_pos(
            launcher_grid_origin(w, h),
            slot,
            launcher_columns(launcher_card(w, h).w),
        );
        let bottom = top + config::design().launcher.tile_size;
        let target = self
            .launcher_scroll_target
            .max(bottom - viewport.bottom())
            .min(top - viewport.y);
        self.scroll_launcher(w, h, target - self.launcher_scroll_target);
        self.launcher_selection = Some(slot);
    }

    pub fn search_results(&self) -> Rc<[SearchItem]> {
        self.filtered
            .get_or_init(|| {
                let query = self.launcher_query.trim().to_lowercase();
                if query.is_empty() {
                    return (0..self.apps.len()).map(SearchItem::App).collect();
                }
                let q = query.as_str();
                let mut out = Vec::new();
                for (i, a) in self.apps.iter().enumerate() {
                    if let Some(score) = rank(&a.name, q) {
                        out.push((score, SearchItem::App(i)));
                    }
                }
                for (i, (_, name)) in self.search_windows.iter().enumerate() {
                    if let Some(score) = rank(name, q) {
                        out.push((score, SearchItem::Window(i)));
                    }
                }
                for (i, (_, label, keywords)) in TARGETS.iter().enumerate() {
                    if let Some(score) = rank(label, q).or_else(|| {
                        (q.chars().count() > 1
                            && keywords.split_whitespace().any(|term| term.starts_with(q))
                            || q.contains(' ') && keywords.contains(q))
                        .then_some(3)
                    }) {
                        out.push((score, SearchItem::Setting(i)));
                    }
                }
                out.sort_by_key(|(score, _)| *score);
                out.into_iter().map(|(_, item)| item).collect()
            })
            .clone()
    }

    pub fn result_app(&self, slot: usize) -> Option<&AppEntry> {
        let SearchItem::App(i) = *self.search_results().get(slot)? else {
            return None;
        };
        self.apps.get(i)
    }
    pub fn result_window(&self, i: usize) -> Option<Window> {
        self.search_windows.get(i).map(|(win, _)| win.clone())
    }
    fn result_label(&self, item: SearchItem) -> (&str, &str, &str) {
        match item {
            SearchItem::App(i) => (&self.apps[i].name, "", ""),
            SearchItem::Window(i) => (&self.search_windows[i].1, "web_asset", "Window"),
            SearchItem::Setting(i) => (TARGETS[i].1, "tune", "Settings"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_result(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        item: SearchItem,
        x: f32,
        y: f32,
        scale: f32,
    ) {
        if let SearchItem::App(i) = item {
            self.draw_launcher_tile(s, fonts, theme, &self.apps[i], x, y, scale);
            return;
        }
        let (title, glyph, kind) = self.result_label(item);
        let side = config::design().launcher.tile_size;
        let center = (x + side / 2., y + side * 0.28);
        s.circle(
            center.0,
            center.1,
            side * 0.21 * scale,
            theme.secondary_container,
        );
        fonts.draw_icon_centered(
            s,
            center.0,
            center.1,
            glyph,
            side * 0.24 * scale,
            theme.on_secondary_container,
        );
        let label = fit_text(fonts, material::body(), title, (side - 6.).max(1.));
        fonts.draw_text_centered(
            s,
            (center.0, y + side * 0.65),
            material::body(),
            &label,
            theme.on_surface,
        );
        fonts.draw_text_centered(
            s,
            (center.0, y + side * 0.84),
            material::label(),
            kind,
            theme.primary,
        );
    }
    pub(super) fn result_tile(
        &mut self,
        fonts: &mut Fonts,
        theme: &Theme,
        item: SearchItem,
        slot: usize,
    ) -> MemoryRenderBuffer {
        let selected = self.launcher_selection == Some(slot);
        if !selected {
            if let SearchItem::App(i) = item {
                let app = self.apps[i].clone();
                return self.app_tile(fonts, theme, &app, 1., false);
            }
        }
        let (label, glyph, _) = self.result_label(item);
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .str(label)
            .str(glyph)
            .bool(selected)
            .u64(slot as u64)
            .finish();
        let id = if selected {
            "search:selected".to_string()
        } else {
            format!("search:{slot}")
        };
        if let Some(piece) = self
            .app_tiles
            .get(&id)
            .and_then(|pieces| pieces.first())
            .filter(|p| p.key == key)
        {
            return piece.buffer.clone();
        }
        let size = config::design().launcher.tile_size.ceil() as u32;
        let mut surface = Surface::new(size, size);
        if selected {
            surface.fill_round_rect(
                0.,
                0.,
                size as f32,
                size as f32,
                config::design().shape.large,
                Theme::with_alpha(theme.primary, 0.16),
            );
        }
        self.draw_result(&mut surface, fonts, theme, item, 0., 0., 1.);
        let buffer = surface.to_memory_buffer();
        self.app_tiles.insert(
            id,
            vec![Piece {
                key,
                surface,
                buffer: buffer.clone(),
            }],
        );
        buffer
    }
}
