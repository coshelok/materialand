//! Android session. System controls share their geometry with pointer input.
use super::*;

mod favorites;
pub(super) use favorites::default_pins;
mod icons;
mod wallpaper;
pub(super) use wallpaper::{bloom, horizon};

fn system_russian() -> bool {
    static RU: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *RU.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty())
            .is_some_and(|value| value.split(['.', '_', '-', '@']).next() == Some("ru"))
    })
}

pub(super) fn russian() -> bool {
    let d = config::design();
    d.navigation.mode == "android"
        && (d.android.language == "ru" || d.android.language == "auto" && system_russian())
}

pub(super) fn text<'a>(en: &'a str, ru: &'a str) -> &'a str {
    if russian() {
        ru
    } else {
        en
    }
}

pub(super) fn date(now: &crate::app::clock::LocalTime) -> String {
    if russian() {
        let days = [
            "Понедельник",
            "Вторник",
            "Среда",
            "Четверг",
            "Пятница",
            "Суббота",
            "Воскресенье",
        ];
        let months = [
            "января",
            "февраля",
            "марта",
            "апреля",
            "мая",
            "июня",
            "июля",
            "августа",
            "сентября",
            "октября",
            "ноября",
            "декабря",
        ];
        format!(
            "{}, {} {}",
            days[now.weekday],
            now.day,
            months[now.month as usize - 1]
        )
    } else {
        let days = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        format!(
            "{}, {} {}",
            days[now.weekday],
            now.day,
            crate::app::clock::MONTHS[now.month as usize - 1]
        )
    }
}
