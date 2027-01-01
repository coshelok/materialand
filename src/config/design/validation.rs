//! Reject invalid designs before they can reach allocation, geometry or springs.
use super::*;
use crate::theme::{parse_role_color, parse_seed, valid_role, ColorVariant};
use toml_edit::{DocumentMut, Item};

pub(super) fn validate(d: &Design, doc: &DocumentMut) -> io::Result<()> {
    fn require(ok: bool, message: &str) -> io::Result<()> {
        if ok {
            Ok(())
        } else {
            Err(invalid(message))
        }
    }
    require(
        matches!(d.schema_version, 1..=3),
        "unsupported design schema_version",
    )?;
    require(
        matches!(d.appearance.palette_source.as_str(), "system" | "local")
            && matches!(d.appearance.color_mode.as_str(), "auto" | "light" | "dark"),
        "invalid palette source or color mode",
    )?;
    require(
        (1..=500).contains(&d.notifications.history_limit)
            && d.notifications.default_seconds <= 3600,
        "invalid notification history or timeout",
    )?;
    let mut keys = std::collections::HashSet::new();
    require(
        d.shortcuts.len() == 7
            && [
                "home", "launcher", "shade", "overview", "terminal", "theme", "close",
            ]
            .iter()
            .all(|name| {
                d.shortcuts.get(*name).is_some_and(|k| {
                    (matches!(k.as_str(), "Tab" | "Return")
                        || (k.len() == 1 && k.as_bytes()[0].is_ascii_lowercase()))
                        && keys.insert(k)
                })
            }),
        "shortcuts require distinct lowercase letters, Tab or Return",
    )?;
    let dock = &d.smart_dock;
    let mut tiles = std::collections::HashSet::new();
    require(
        !dock.tiles.is_empty()
            && dock.tiles.iter().all(|tile| {
                !matches!(
                    tile,
                    QuickAction::DarkMode | QuickAction::Quiet | QuickAction::ReduceMotion
                ) && tiles.insert(tile)
            }),
        "smart_dock.tiles needs a nonempty list of distinct Smart Dock controls",
    )?;
    tiles.clear();
    require(
        !d.android.tiles.is_empty()
            && d.android.tiles.iter().all(|tile| {
                !matches!(tile, QuickAction::Settings | QuickAction::Brightness)
                    && tiles.insert(tile)
            }),
        "android.tiles needs a nonempty list of distinct Android controls",
    )?;
    tiles.clear();
    require(
        d.android.compact_tiles.iter().all(|tile| {
            matches!(
                tile,
                QuickAction::DarkMode
                    | QuickAction::NightLight
                    | QuickAction::Quiet
                    | QuickAction::ReduceMotion
            ) && tiles.insert(tile)
        }),
        "android.compact_tiles accepts dark_mode, night_light, quiet and reduce_motion once each",
    )?;
    require(
        (1..=3).contains(&d.android.tile_columns),
        "android.tile_columns must be in 1..=3",
    )?;
    let mut items = std::collections::HashSet::new();
    require(
        (32.0..=128.0).contains(&dock.height)
            && (16.0..=dock.height).contains(&dock.icon_size)
            && (0.0..=32.0).contains(&dock.gap),
        "invalid Smart Dock dimensions",
    )?;
    require(
        dock.tray.iter().all(|v| {
            matches!(
                v.as_str(),
                "clock" | "notifications" | "wifi" | "bluetooth" | "battery"
            ) && items.insert(v)
        }),
        "unknown or duplicate tray item",
    )?;
    require(
        (2.0..=30.0).contains(&d.input.touchpad.scroll_friction)
            && (20.0..=300.0).contains(&d.input.touchpad.swipe_distance),
        "touchpad scroll_friction must be in 2..30 and swipe_distance in 20..300",
    )?;
    require(
        (2..=6).contains(&d.shade.wide_columns),
        "shade.wide_columns must be in 2..=6",
    )?;
    require(
        (1..=16).contains(&d.home.max_columns) && (1..=16).contains(&d.launcher.max_columns),
        "home and launcher max_columns must be in 1..=16",
    )?;
    require(
        (1..=16).contains(&d.home.max_rows),
        "home.max_rows must be in 1..=16",
    )?;
    require(
        (1..=4).contains(&d.overview.grid_rows) && (1..=6).contains(&d.overview.grid_columns),
        "overview grid must have 1..4 rows and 1..6 columns",
    )?;
    require(
        (0.5..=1.0).contains(&d.overview.side_scale),
        "overview.side_scale must be in 0.5..=1",
    )?;
    require(
        d.home.page_dot_gap >= 2.0 * d.home.page_dot_radius,
        "home page dots must not overlap",
    )?;
    require(
        matches!(d.appearance.theme.as_str(), "light" | "dark"),
        "appearance.theme must be light or dark",
    )?;
    require(
        ColorVariant::from_name(&d.appearance.variant).is_some(),
        "unknown appearance.variant",
    )?;
    require(
        d.appearance.seed.is_empty() || parse_seed(&d.appearance.seed).is_some(),
        "invalid appearance.seed",
    )?;
    require(
        matches!(
            d.navigation.mode.as_str(),
            "android" | "tablet" | "desktop" | "smart_dock"
        ),
        "navigation.mode must be android, tablet, smart_dock or desktop",
    )?;
    require(
        matches!(d.android.navigation.as_str(), "buttons" | "gestures"),
        "android.navigation must be buttons or gestures",
    )?;
    require(
        matches!(d.android.clock.as_str(), "digital" | "analog"),
        "android.clock must be digital or analog",
    )?;
    require(
        matches!(
            d.android.wallpaper.as_str(),
            "horizon" | "bloom" | "tonal" | "image"
        ),
        "android.wallpaper must be horizon, bloom, tonal or image",
    )?;
    require(
        matches!(
            d.appearance.wallpaper_mode.as_str(),
            "fill" | "fit" | "center"
        ) && (0.0..=1.0).contains(&d.appearance.wallpaper_x)
            && (0.0..=1.0).contains(&d.appearance.wallpaper_y),
        "wallpaper_mode must be fill, fit or center and anchors must be within 0..1",
    )?;
    require(
        matches!(d.android.language.as_str(), "auto" | "en" | "ru"),
        "android.language must be auto, en or ru",
    )?;
    require(
        matches!(
            d.navigation.visual_profile.as_str(),
            "pixel_tablet_2025" | "custom"
        ),
        "navigation.visual_profile must be pixel_tablet_2025 or custom",
    )?;
    require(
        d.navigation.width >= 4.0 * d.navigation.height,
        "navigation.width must fit four controls",
    )?;
    require(
        d.split.handle_width <= d.split.divider_width,
        "split.handle_width must fit the divider",
    )?;
    require(
        d.split.divider_hit_width >= d.split.divider_width,
        "split.divider_hit_width must cover the divider",
    )?;
    require(
        d.overview.dismiss_damping >= 1.0,
        "overview.dismiss_damping must be at least 1 to prevent a dismissal rebound",
    )?;
    require(
        (0.1..=30.0).contains(&d.overview.close_response_timeout),
        "overview.close_response_timeout must be in 0.1..=30 seconds",
    )?;
    require(
        d.drag.threshold >= 1.0 && (0.1..=5.0).contains(&d.drag.page_delay),
        "invalid drag threshold or page delay",
    )?;
    require(
        d.statusbar.font_size >= 1.0 && d.statusbar.font_size * 1.25 <= d.statusbar.height,
        "statusbar.font_size line height must fit the strip",
    )?;
    require(
        d.statusbar.icon_size <= d.statusbar.height
            && d.statusbar.icon_size <= d.statusbar.item_width
            && d.statusbar.icon_size <= d.statusbar.battery_width,
        "statusbar icons must fit the strip and their hit areas",
    )?;
    require(
        d.shade.clock_line_height >= d.shade.clock_size,
        "shade.clock_line_height must cover clock_size",
    )?;
    require(
        matches!(
            d.apps.icon_shape.as_str(),
            "circle" | "rounded_square" | "squircle"
        ),
        "unsupported apps.icon_shape",
    )?;
    require(
        matches!(d.home.clock_side.as_str(), "left" | "right"),
        "home.clock_side must be left or right",
    )?;
    require(
        matches!(d.fonts.family.as_str(), "auto" | "google_sans" | "roboto")
            && matches!(d.fonts.symbols.as_str(), "auto" | "rounded" | "classic"),
        "unknown shell font family or symbol set",
    )?;
    require(
        (0.85..=1.25).contains(&d.fonts.scale) && (12.0..=22.0).contains(&d.apps.label_size),
        "fonts.scale must be 0.85–1.25 and apps.label_size must be 12–22",
    )?;
    numbers(doc.as_item(), "")?;
    require(
        d.dock.icon_size <= d.dock.height,
        "dock.icon_size must fit dock.height",
    )?;
    require(
        d.shadow.padding >= d.shadow.spread,
        "shadow.padding must cover shadow.spread",
    )?;
    require(
        d.floating_dock.shadow_padding >= d.floating_dock.shadow_spread,
        "floating_dock.shadow_padding must cover shadow_spread",
    )?;
    require(
        d.launcher.min_width <= d.launcher.width && d.launcher.min_height <= d.launcher.max_height,
        "launcher minimum size exceeds maximum size",
    )?;
    require(
        d.calendar.min_row_height <= d.calendar.max_row_height,
        "calendar row height limits are reversed",
    )?;
    require(
        d.apps.medallion_radius <= d.apps.icon_center_y
            && 2.0 * d.apps.medallion_radius <= d.launcher.tile_size,
        "app medallion must fit its tile",
    )?;
    require(
        d.switch.handle_off_radius <= d.switch.height / 2.0
            && d.switch.handle_on_radius <= d.switch.height / 2.0,
        "switch handles must fit the track",
    )?;
    require(
        d.switch.width >= d.switch.height,
        "switch.width must be at least switch.height",
    )?;
    require(
        d.window.cascade_count >= 1 && d.window.cascade_count <= 256,
        "window.cascade_count must be in 1..256",
    )?;
    require(
        d.motion.effects_damping >= 1.0,
        "motion.effects_damping must be at least 1 to keep opacity bounded",
    )?;
    require(
        d.shadow.inner_alpha + d.shadow.outer_alpha <= 1.0,
        "combined shadow opacity exceeds 1",
    )?;
    require(
        (0.5..=1.0).contains(&d.motion.press_scale),
        "motion.press_scale must be in 0.5..1",
    )?;
    require(
        (0.0..=1.0).contains(&d.motion.window_initial_alpha)
            && (0.0..=0.5).contains(&d.motion.window_close_shrink),
        "invalid window animation opacity or shrink",
    )?;
    require(d.cursor.size <= 256.0, "cursor.size must not exceed 256")?;
    for color in [
        &d.cursor.fill_light,
        &d.cursor.fill_dark,
        &d.cursor.outline_light,
        &d.cursor.outline_dark,
    ] {
        require(
            parse_role_color(color).is_some(),
            "cursor colors must be #RRGGBB",
        )?;
    }
    for glow in [d.wallpaper.glow_one, d.wallpaper.glow_two] {
        require(
            glow[2] > 0.0 && (0.0..=1.0).contains(&glow[3]),
            "wallpaper glow needs a positive radius and opacity in 0..1",
        )?;
    }
    for (name, color) in d.colors.light.iter().chain(d.colors.dark.iter()) {
        require(
            valid_role(name),
            &format!("unknown Material color role: {name}"),
        )?;
        require(
            parse_role_color(color).is_some(),
            &format!("colors.{name} must be #RRGGBB"),
        )?;
    }
    for (name, item) in doc["typography"]
        .as_table_like()
        .expect("typed typography")
        .iter()
    {
        let size = item["size"]
            .as_float()
            .or_else(|| item["size"].as_integer().map(|n| n as f64))
            .unwrap_or_default();
        let height = item["line_height"]
            .as_float()
            .or_else(|| item["line_height"].as_integer().map(|n| n as f64))
            .unwrap_or_default();
        require(
            size >= 1.0 && height >= size && height <= 512.0,
            &format!("typography.{name}: line_height must cover a positive size"),
        )?;
    }
    Ok(())
}
fn numbers(item: &Item, path: &str) -> io::Result<()> {
    if let Some(table) = item.as_table_like() {
        for (key, item) in table.iter() {
            numbers(item, &format!("{path}.{key}"))?;
        }
    } else if let Some(value) = item
        .as_float()
        .or_else(|| item.as_integer().map(|n| n as f64))
    {
        let signed = path.ends_with(".offset_y")
            || path.ends_with("_offset_y")
            || path.ends_with(".tracking");
        let (min, max) = if path.starts_with(".motion.")
            || (path.starts_with(".overview.")
                && (path.ends_with("_stiffness") || path.ends_with("_damping")))
        {
            if path.ends_with("speed") {
                (0.5, 2.0)
            } else if path.ends_with(".bounce") {
                (0.0, 1.5)
            } else if path.ends_with("_damping") {
                (0.3, 2.0)
            } else if path.ends_with("_stiffness") {
                (1.0, 4000.0)
            } else if path.ends_with("_duration") {
                (0.01, 5.0)
            } else if path.ends_with("_scale") {
                (0.01, 1.0)
            } else if path.ends_with("overshoot_limit") {
                (1.0, 1.15)
            } else {
                (0.0, 256.0)
            }
        } else if path.starts_with(".state.")
            || path.ends_with("_alpha")
            || path.contains("_mix")
            || path.ends_with("_tint")
        {
            (0.0, 1.0)
        } else if path.starts_with(".shadow.layers") {
            (1.0, 32.0)
        } else if signed {
            (-4096.0, 4096.0)
        } else {
            (0.0, 4096.0)
        };
        if !value.is_finite() || !(min..=max).contains(&value) {
            return Err(invalid(format!(
                "{} must be finite and in {min}..={max}",
                path.trim_start_matches('.')
            )));
        }
        let size_field = path.ends_with("width")
            || path.ends_with("height")
            || path.ends_with("size")
            || path.ends_with("gap")
            || path.ends_with("row_h");
        if size_field && value < 1.0 && !path.ends_with("gap") {
            return Err(invalid(format!("{path} must be at least 1")));
        }
    } else if let Some(array) = item.as_array() {
        if path.ends_with("_icons")
            || matches!(
                path,
                ".smart_dock.tray"
                    | ".smart_dock.tiles"
                    | ".android.tiles"
                    | ".android.compact_tiles"
            )
        {
            return Ok(());
        }
        for value in array {
            let number = value
                .as_float()
                .or_else(|| value.as_integer().map(|n| n as f64))
                .ok_or_else(|| invalid(format!("{path} needs numbers")))?;
            if !number.is_finite() || !(-2.0..=2.0).contains(&number) {
                return Err(invalid(format!("{path} has invalid coordinates")));
            }
        }
        if path.starts_with(".easing.") {
            let values: Vec<_> = array
                .iter()
                .filter_map(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
                .collect();
            if values.len() != 4
                || !(0.0..=1.0).contains(&values[0])
                || !(0.0..=1.0).contains(&values[2])
            {
                return Err(invalid("easing x coordinates must be in 0..1"));
            }
        }
    }
    Ok(())
}
