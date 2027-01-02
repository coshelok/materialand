//! Typed launcher destinations. Only application entries can be pinned or dragged.
use super::*;
use crate::{app::settings::TARGETS, desktop::State};
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchItem {
    App(usize),
    Window(usize),
    Setting(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    Apps,
    Windows,
    Settings,
}

impl Scope {
    pub(super) fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::All => (ui("All", "Все"), "search"),
            Self::Apps => (ui("Apps", "Приложения"), "apps"),
            Self::Windows => (ui("Windows", "Окна"), "web_asset"),
            Self::Settings => (ui("Settings", "Настройки"), "tune"),
        }
    }
}

#[derive(PartialEq)]
pub(super) struct SearchWindow {
    window: Window,
    pub(super) title: String,
    pub(super) app: String,
    pub(super) icon: String,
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
                let DockItem::Focus {
                    window, key, app, ..
                } = item
                else {
                    return None;
                };
                let meta = self.window_meta(window);
                let name = app
                    .as_ref()
                    .map(|app| app.name.clone())
                    .unwrap_or(meta.app_id);
                Some(SearchWindow {
                    window: window.clone(),
                    title: if meta.title.trim().is_empty() {
                        name.clone()
                    } else {
                        meta.title
                    },
                    app: name,
                    icon: key.clone(),
                })
            })
            .collect::<Vec<_>>();
        windows.sort_by_cached_key(|entry| {
            std::cmp::Reverse(self.windows.recent.iter().rposition(|w| w == &entry.window))
        });
        self.shell.search_source = Some(Rc::downgrade(items));
        if self.shell.search_windows == windows {
            return false;
        }
        if !matches!(self.shell.scope(), Scope::All | Scope::Windows) {
            self.shell.search_windows = windows;
            return false;
        }
        // A player or terminal can change its title while the user is
        // navigating. Follow the selected window across changes in MRU order.
        let selected = self.shell.selected_item().and_then(|item| match item {
            SearchItem::Window(i) => {
                let old = &self.shell.search_windows.get(i)?.window;
                windows
                    .iter()
                    .position(|w| &w.window == old)
                    .map(SearchItem::Window)
            }
            other => Some(other),
        });
        self.shell.search_windows = windows;
        self.shell.refresh_results(selected);
        self.shell.cancel_result_press();
        true
    }
}

// Keep exact/prefix matches ahead of word starts, substrings and metadata.
// A multi-word query can use different fields and needn't be in label order.
fn rank(name: &str, query: &str, aliases: impl IntoIterator<Item = impl AsRef<str>>) -> Option<u8> {
    if query.is_empty() {
        return Some(0);
    }
    let name = name.to_lowercase();
    if name == query {
        return Some(0);
    }
    if name.starts_with(query) {
        return Some(1);
    }
    if name
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(query))
    {
        return Some(2);
    }
    if name.contains(query) {
        return Some(3);
    }
    if query.split_whitespace().all(|word| name.contains(word)) {
        return Some(4);
    }
    if query.chars().count() < 2 {
        return None;
    }
    let aliases: Vec<_> = aliases
        .into_iter()
        .map(|s| s.as_ref().to_lowercase())
        .collect();
    query
        .split_whitespace()
        .all(|word| {
            name.contains(word)
                || aliases.iter().any(|s| {
                    s.split(|c: char| !c.is_alphanumeric())
                        .any(|term| term.starts_with(word))
                        || s.starts_with(word)
                })
        })
        .then_some(5)
}

impl Shell {
    pub(super) fn selected_item(&self) -> Option<SearchItem> {
        let slot = self.launcher_selection?;
        self.search_results().get(slot).copied()
    }

    /// Keep explicit keyboard selection only while the same destination
    /// still matches. Pointer presses belong to the old layout.
    pub(super) fn refresh_results(&mut self, selected: Option<SearchItem>) {
        self.filtered.take();
        self.launcher_selection = selected.and_then(|item| {
            self.search_results()
                .iter()
                .position(|candidate| *candidate == item)
        });
    }

    pub fn scope(&self) -> Scope {
        if self.search_scope == Scope::All && self.launcher_query.trim().is_empty() {
            Scope::Apps
        } else {
            self.search_scope
        }
    }

    pub(super) fn scopes(&self) -> &'static [Scope] {
        let scopes = &[Scope::All, Scope::Apps, Scope::Windows, Scope::Settings];
        &scopes[usize::from(self.launcher_query.trim().is_empty())..]
    }

    pub fn set_scope(&mut self, scope: Scope) {
        self.search_scope = if scope == Scope::Apps && self.launcher_query.trim().is_empty() {
            Scope::All
        } else {
            scope
        };
        self.filtered.take();
        self.reset_launcher_scroll();
    }

    pub fn cycle_scope(&mut self, reverse: bool) {
        let scopes = self.scopes();
        let index = scopes.iter().position(|&s| s == self.scope()).unwrap_or(0);
        let step = if reverse { scopes.len() - 1 } else { 1 };
        self.set_scope(scopes[(index + step) % scopes.len()]);
    }

    pub fn clear_launcher_query(&mut self) {
        self.launcher_query.clear();
        self.set_scope(Scope::All);
    }

    pub fn launcher_push(&mut self, c: char) {
        if !c.is_control() && self.launcher_query.chars().count() < 128 {
            self.launcher_query.push(c);
            self.set_scope(self.search_scope);
        }
    }

    pub fn launcher_backspace(&mut self, word: bool) {
        let text = &self.launcher_query;
        let new_len = if word {
            text.trim_end()
                .rfind(char::is_whitespace)
                .map(|i| text[..i].trim_end().len())
        } else {
            text.grapheme_indices(true).next_back().map(|(i, _)| i)
        };
        self.launcher_query.truncate(new_len.unwrap_or(0));
        self.set_scope(self.search_scope);
    }

    pub fn selected_result(&self, w: f32, h: f32) -> usize {
        self.launcher_selection.unwrap_or_else(|| {
            self.result_layout(w, h)
                .first_visible(self.launcher_scroll(), self.search_results().len())
        })
    }

    pub fn select_result(&mut self, w: f32, h: f32, delta: isize) {
        let Some(last) = self.search_results().len().checked_sub(1) else {
            return;
        };
        let slot = self
            .selected_result(w, h)
            .saturating_add_signed(delta)
            .min(last);
        self.cancel_result_press();
        self.launcher_selection = Some(slot);
        self.clamp_launcher_scroll(w, h);
    }

    /// The packaged AIMP entry and its older local override can coexist.
    /// Hide only this known alias; both IDs remain available for saved pins.
    fn alias_of(app: &AppEntry, other: &AppEntry) -> bool {
        app.desktop_id.as_deref() == Some("ru.aimp.app.desktop")
            && other.desktop_id.as_deref() == Some("aimp.desktop")
            && other.name == app.name
            && other.terminal == app.terminal
            && matches!(other.icon.as_str(), "aimp" | "ru.aimp.app")
    }

    fn visible_app(&self, app: &AppEntry) -> bool {
        app.desktop_id.as_deref() != Some("ru.aimp.app.desktop")
            || !self.apps.iter().any(|other| Self::alias_of(app, other))
    }

    /// Keep a previously pinned alias reachable by its original ID, even
    /// when a local override has since replaced it in the application grid.
    pub(crate) fn pin_choices(&self) -> impl Iterator<Item = (&AppEntry, bool)> {
        self.apps.iter().filter_map(|app| {
            let pinned = self.is_pinned(app);
            (pinned
                || self.visible_app(app)
                    && !self.pinned.iter().any(|other| Self::alias_of(other, app)))
            .then_some((app, pinned))
        })
    }

    pub fn search_results(&self) -> Rc<[SearchItem]> {
        self.filtered
            .get_or_init(|| {
                let query = self.launcher_query.trim().to_lowercase();
                let scope = self.scope();
                if self.grid_visible() {
                    return self
                        .apps
                        .iter()
                        .enumerate()
                        .filter(|(_, app)| self.visible_app(app))
                        .map(|(i, _)| SearchItem::App(i))
                        .collect();
                }
                let mut out = Vec::new();
                if matches!(scope, Scope::All | Scope::Apps) {
                    for (i, a) in self
                        .apps
                        .iter()
                        .enumerate()
                        .filter(|(_, app)| self.visible_app(app))
                    {
                        if let Some(score) = rank(&a.name, &query, a.search_terms.iter()) {
                            out.push((score, SearchItem::App(i)));
                        }
                    }
                }
                if matches!(scope, Scope::All | Scope::Windows) {
                    for (i, entry) in self.search_windows.iter().enumerate() {
                        if let Some(score) = rank(&entry.title, &query, [&entry.app]) {
                            out.push((score, SearchItem::Window(i)));
                        }
                    }
                }
                if matches!(scope, Scope::All | Scope::Settings) {
                    for (i, (_, label, keywords)) in TARGETS.iter().enumerate() {
                        let local = android::setting_label(i);
                        let score = rank(
                            local,
                            &query,
                            keywords.split_whitespace().chain(std::iter::once(*label)),
                        );
                        // The English page name remains a first-class label
                        // with a translated UI, including the first keypress.
                        let english = (local != *label)
                            .then(|| rank(label, &query, std::iter::empty::<&str>()))
                            .flatten();
                        if let Some(score) = score.into_iter().chain(english).min() {
                            out.push((score, SearchItem::Setting(i)));
                        }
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
        self.search_windows.get(i).map(|entry| entry.window.clone())
    }
}
