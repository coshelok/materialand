//! Resolve useful initial shortcuts from the real catalog. User lists,
//! including explicitly empty ones, always take precedence.
use super::*;

use config::SETTINGS_ID;

fn role(app: &AppEntry) -> &'static str {
    let icon = config::icon_for_key(&app.icon);
    if icon != "apps" {
        return icon;
    }
    config::icon_for_key(&format!(
        "{} {}",
        app.desktop_app_id().unwrap_or_default(),
        app.name
    ))
}

pub(in crate::shell) fn default_pins(apps: &[AppEntry], terminal: &AppEntry) -> Vec<AppEntry> {
    if !android_mode() {
        return vec![terminal.clone()];
    }
    let mut list = Vec::new();
    for target in [
        "public",
        "folder",
        "terminal",
        "code",
        "music_note",
        "chat",
        "mail",
        "description",
    ] {
        let found = if target == "terminal" {
            apps.iter()
                .find(|app| *app == terminal)
                .or_else(|| apps.iter().find(|a| role(a) == target))
        } else {
            apps.iter().find(|a| role(a) == target)
        };
        if let Some(app) = found {
            if !list.contains(app) {
                list.push(app.clone());
            }
        }
        if list.len() == 5 {
            break;
        }
    }
    list
}

impl Shell {
    pub(crate) fn builtin_settings() -> Option<AppEntry> {
        let mut settings = config::settings_app()?;
        if android_mode() {
            settings.name = ui("Settings", "Настройки").into();
            settings.icon = "materialand-settings".into();
            settings.search_terms = ["settings", "настройки", "materialand"]
                .map(String::from)
                .into();
            for action in std::sync::Arc::make_mut(&mut settings.actions) {
                action.name = ui("Sound", "Звук").into();
            }
        }
        Some(settings)
    }

    pub(crate) fn session_apps(mut apps: Vec<AppEntry>) -> Vec<AppEntry> {
        // A catalog refresh, a language change and a mode switch can all
        // supply the built-in entry. Preserve a real installed desktop file.
        let builtin = apps
            .iter()
            .position(|a| a.desktop_file.is_none() && a.desktop_id.as_deref() == Some(SETTINGS_ID));
        if let Some(i) = builtin {
            apps.remove(i);
        }
        if (android_mode() || builtin.is_some())
            && !apps
                .iter()
                .any(|a| a.desktop_id.as_deref() == Some(SETTINGS_ID))
        {
            if let Some(settings) = Self::builtin_settings() {
                let name = settings.name.to_lowercase();
                let index = apps.partition_point(|a| a.name.to_lowercase() < name);
                apps.insert(index, settings);
            }
        }
        apps
    }
    pub(in crate::shell) fn home_suggestions(&self) -> Vec<config::Shortcut> {
        if !android_mode() {
            return Vec::new();
        }
        let mut list = Vec::new();
        for target in [
            "chat",
            "mail",
            "photo",
            "calendar_month",
            "calculate",
            "description",
            "movie",
            "settings",
        ] {
            let item = if target == "settings" {
                self.apps
                    .iter()
                    .find(|a| a.desktop_id.as_deref() == Some(SETTINGS_ID))
                    .or_else(|| self.apps.iter().find(|a| role(a) == target))
            } else {
                self.apps.iter().find(|a| role(a) == target)
            };
            if let Some(app) = item {
                if self.is_pinned(app) {
                    continue;
                }
                if list.len() == 5 && target != "settings" {
                    continue;
                }
                list.push(app.identity());
            }
        }
        let count = list.len();
        list.into_iter()
            .enumerate()
            .map(|(i, id)| config::Shortcut {
                id,
                anchor: Some(config::Anchor {
                    page: 0,
                    x: 0.5 + (i as f32 - (count as f32 - 1.) / 2.) / 8.,
                    y: 5. / 6.,
                }),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_favorites_follow_real_apps_and_settings_are_unique() {
        if !config::android_test() {
            return;
        }
        let mut apps = super::super::super::previews::tablet_preview_apps();
        apps.retain(|a| a.icon != "settings" && a.icon != "code");
        apps.sort_by_key(|a| a.name.to_lowercase());
        let apps = Shell::session_apps(apps);
        assert_eq!(apps, Shell::session_apps(apps.clone()));
        let mut s = Shell::new_pending_icons(apps.clone(), ThemeSpec::default());
        let settings = apps
            .iter()
            .find(|app| app.desktop_id.as_deref() == Some(SETTINGS_ID))
            .unwrap();
        assert_eq!(
            settings.command(),
            [
                std::env::current_exe().unwrap().to_str().unwrap(),
                "--settings"
            ]
        );
        assert_eq!(s.pinned.len(), 5);
        assert!(s.pinned.iter().all(|app| apps.contains(app)));
        let shortcuts = s.home_suggestions();
        assert!(shortcuts.iter().any(|e| e.id == settings.identity()));
        assert!(shortcuts
            .iter()
            .all(|e| s.catalog_app(&e.id).is_some_and(|app| !s.is_pinned(&app))));
        let item = s.pinned[0].clone();
        s.toggle_pin(item.clone()).unwrap();
        s.replace_apps(Vec::new(), config::select_terminal(&[]));
        assert!(s.pinned.is_empty());
        s.replace_apps(apps, s.terminal_app.clone());
        assert_eq!(s.pinned.len(), 4);
        assert!(!s.is_pinned(&item));
        let scan = config::settings_app().unwrap();
        let original_id = scan.identity();
        let only_settings = Shell::session_apps(vec![scan]);
        assert_eq!(original_id, only_settings[0].identity());
        assert_eq!(only_settings[0].actions.len(), 1);
        assert!(only_settings[0].matches_app_id("org.materialand.Settings"));
        assert_eq!(only_settings, Shell::session_apps(Vec::new()));
        assert_eq!(only_settings.len(), 1);
        assert!(default_pins(&only_settings, &s.terminal_app).is_empty());
    }
}
