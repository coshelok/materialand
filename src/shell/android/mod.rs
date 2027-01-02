//! Android session. System controls share their geometry with pointer input.
use super::*;

mod drawer;
pub(crate) use drawer::drawer_buttons;
pub(super) use drawer::Drawer;
mod favorites;
pub(super) use favorites::default_pins;
mod artwork;
mod icons;
mod wallpaper;
pub(super) use wallpaper::{bloom, bloom_photo, horizon};

pub(super) fn color(rgb: u32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}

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

pub(crate) fn russian() -> bool {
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

pub(super) fn setting_label(index: usize) -> &'static str {
    let (id, english, _) = crate::app::settings::TARGETS[index];
    if !russian() {
        return english;
    }
    match id {
        "appearance" => "Оформление",
        "taskbar" => "Панель задач",
        "desktop" => "Экран и приложения",
        "windows" => "Окна",
        "input" => "Клавиатура и мышь",
        "motion" => "Анимация",
        "notifications" => "Уведомления и шторка",
        "displays" => "Дисплей",
        "sound" => "Звук",
        "network" => "Сеть",
        "power" => "Питание",
        "advanced" => "Дополнительно",
        "reduce-motion" => "Меньше движения",
        "clock" => "Показывать часы",
        "date" => "Показывать дату",
        "layout" => "Режим рабочего стола",
        "tiles" => "Плитки быстрых настроек",
        "tray" => "Значки в строке состояния",
        "palette" => "Источник цветов",
        "color-mode" => "Цветовая тема",
        "seed" => "Основной цвет",
        "variant" => "Стиль палитры",
        "history" => "Лимит истории",
        _ => english,
    }
}
