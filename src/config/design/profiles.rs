//! Resolve a layout before user overrides. Never reapply it to a live snapshot.
use super::*;
use toml_edit::{value, DocumentMut, Item};

const ANDROID: &str = include_str!("../../../config/android.toml");
const OLD_MOTION: &str = include_str!("../../../config/legacy-motion.toml");
const OLD_TABLET: &str = include_str!("../../../config/legacy-tablet.toml");

pub(super) fn android_defaults() -> Design {
    resolve(&DocumentMut::new(), DEFAULT_CONFIG.parse().unwrap())
        .unwrap()
        .1
}

#[cfg(test)]
pub(super) fn fixture(text: &str) -> Design {
    resolve(&text.parse().unwrap(), DEFAULT_CONFIG.parse().unwrap())
        .unwrap()
        .1
}

fn setting<'a>(doc: &'a DocumentMut, table: &str, key: &str) -> Option<&'a Item> {
    doc.get(table)?.get(key)
}

pub(super) fn inherited(doc: &DocumentMut, mut base: DocumentMut) -> io::Result<DocumentMut> {
    let get = |section, key| {
        setting(doc, section, key)
            .unwrap_or(&base[section][key])
            .clone()
    };
    let mode = get("navigation", "mode");
    if mode.as_str() == Some("android") {
        let gestures = get("android", "navigation").as_str() == Some("gestures");
        let mut profile = ANDROID.parse::<DocumentMut>().unwrap();
        if gestures {
            profile["dock"]["margin"] = value(34.);
            profile["launcher"]["bottom_padding"] = value(38.);
        }
        document::merge(base.as_table_mut(), profile.as_table());
    } else if mode.as_str() == Some("smart_dock") {
        let height = get("smart_dock", "height");
        let size = get("smart_dock", "icon_size");
        let gap = get("smart_dock", "gap");
        let pixels = size
            .as_float()
            .or_else(|| size.as_integer().map(|n| n as f64))
            .ok_or_else(|| invalid("smart_dock.icon_size must be numeric"))?;
        base["dock"]["height"] = height.clone();
        base["dock"]["icon_size"] = size;
        base["dock"]["glyph_size"] = value(pixels * 0.64);
        base["dock"]["gap"] = gap;
        base["dock"]["padding"] = value(10.);
        base["dock"]["margin"] = value(0.);
        base["statusbar"]["height"] = height;
        base["statusbar"]["padding"] = value(6.);
    }
    let preset = setting(doc, "motion", "preset")
        .unwrap_or(&base["motion"]["preset"])
        .as_str();
    let (rate, floor) = match preset {
        Some("expressive") => return Ok(base),
        Some("standard") => (1., 0.9),
        Some("smooth") => (0.86, 1.),
        Some("responsive") => (1.24, 0.83),
        Some("legacy") => {
            document::merge(
                base.as_table_mut(),
                OLD_MOTION.parse::<DocumentMut>().unwrap().as_table(),
            );
            return Ok(base);
        }
        _ => return Err(invalid("unknown motion.preset")),
    };
    for section in ["motion", "overview"] {
        for (key, item) in base[section].as_table_like_mut().unwrap().iter_mut() {
            if key.ends_with("_stiffness") {
                document::replace_value(
                    item,
                    value((numeric(item).unwrap() * rate * rate).round()),
                );
            } else if key.ends_with("_damping") {
                document::replace_value(item, value(numeric(item).unwrap().max(floor)));
            }
        }
    }
    Ok(base)
}

pub(super) fn merged(doc: &DocumentMut, base: DocumentMut) -> io::Result<DocumentMut> {
    let mut resolved = inherited(doc, base)?;
    document::merge(resolved.as_table_mut(), doc.as_table());
    Ok(resolved)
}

pub(super) fn resolve(doc: &DocumentMut, base: DocumentMut) -> io::Result<(DocumentMut, Design)> {
    let resolved = merged(doc, base)?;
    let design = parse_document(&resolved)?;
    Ok((resolved, design))
}

// Match the generator, not just schema_version. A short hand-written file
// (including a value numerically equal to a past default) is always explicit.
fn generated(doc: &DocumentMut) -> bool {
    let full = [
        "home",
        "apps",
        "shade",
        "overview",
        "dock",
        "launcher",
        "statusbar",
        "motion",
        "typography",
        "cursor",
        "calendar",
        "quick_settings",
        "app_menu",
        "wallpaper",
        "window",
    ]
    .iter()
    .all(|section| {
        doc.get(section)
            .and_then(Item::as_table_like)
            .is_some_and(|t| t.len() >= 4)
    });
    full && doc.to_string().starts_with("# Materialand configuration.")
        && setting(doc, "home", "widget_width").is_some()
        && setting(doc, "motion", "sheet_stiffness").is_some()
        && (setting(doc, "motion", "preset").is_none()
            || setting(doc, "motion", "speed").is_none()
                && setting(doc, "apps", "icon_shape").is_none())
}

/// In a new file, leave profile-dependent fields out of the override layer.
/// Keep all other annotations (including font and input options).
pub(super) fn omit_inherited(doc: &mut DocumentMut, legacy: bool) {
    let mut reference = DEFAULT_CONFIG.parse::<DocumentMut>().unwrap();
    // Distinguish the old template by its cluster of metrics. Never match
    // individual overrides against every template in history.
    let old = [
        ("dock", "height", 80.),
        ("home", "max_width", 1120.),
        ("launcher", "width", 1000.),
        ("apps", "medallion_radius", 28.),
        ("shade", "width", 1000.),
    ]
    .iter()
    .filter(|(s, k, n)| setting(doc, s, k).is_some_and(|v| numeric(v) == Some(*n)))
    .count()
        >= 3;
    if old {
        document::merge(
            reference.as_table_mut(),
            OLD_TABLET.parse::<DocumentMut>().unwrap().as_table(),
        );
    }
    if legacy {
        document::merge(
            reference.as_table_mut(),
            OLD_MOTION.parse::<DocumentMut>().unwrap().as_table(),
        );
    }
    let profile = ANDROID.parse::<DocumentMut>().unwrap();
    for (name, section) in reference.iter() {
        let Some(table) = doc.get_mut(name).and_then(Item::as_table_like_mut) else {
            continue;
        };
        let Some(defaults) = section.as_table_like() else {
            continue;
        };
        for (key, default) in defaults.iter() {
            let metric = setting(&profile, name, key).is_some()
                || matches!(
                    name,
                    "calendar" | "app_menu" | "quick_settings" | "shade" | "statusbar"
                ) && numeric(default).is_some()
                || name == "launcher" && key == "max_height"
                || name == "overview" && matches!(key, "header_height" | "margin");
            let spring = matches!(name, "motion" | "overview")
                && (key.ends_with("_stiffness") || key.ends_with("_damping"));
            // Earlier templates used 0.9 and later ones 0.76. Keep both
            // possibilities when the generation is ambiguous.
            if legacy && old && name == "motion" && key == "window_damping" {
                continue;
            }
            if !(metric || spring) {
                continue;
            }
            if !legacy || table.get(key).is_some_and(|v| same(v, default)) {
                table.remove(key);
            }
        }
    }
}

fn numeric(item: &Item) -> Option<f64> {
    item.as_float()
        .or_else(|| item.as_integer().map(|i| i as f64))
}

fn same(a: &Item, b: &Item) -> bool {
    a.as_value()
        .zip(b.as_value())
        .is_some_and(|(x, y)| compact::equal_value(x, y))
}

#[derive(Default)]
pub(super) struct Migration {
    android: bool,
    profile: bool,
}

impl Migration {
    pub(super) fn prepare(user: &mut DocumentMut) -> Self {
        let full = generated(user);
        let version = user
            .get("schema_version")
            .map_or(if full { 1 } else { 3 }, |v| v.as_integer().unwrap_or(0));
        let mode = setting(user, "navigation", "mode").and_then(Item::as_str);
        let profile = setting(user, "navigation", "visual_profile").and_then(Item::as_str);
        let adopt = (version == 1 && mode == Some("tablet"))
            || ((1..3).contains(&version)
                && mode == Some("smart_dock")
                && profile == Some("pixel_tablet_2025"));
        let migration = Self {
            android: version == 1 || adopt,
            profile: full
                && profile != Some("custom")
                && (adopt || matches!(mode, None | Some("android" | "tablet" | "smart_dock"))),
        };
        document::migrate_palette(user);
        if migration.android {
            document::replace_value(&mut user["schema_version"], value(3));
            if adopt {
                document::replace_value(&mut user["navigation"]["mode"], value("android"));
            }
        }
        if migration.profile {
            omit_inherited(user, true);
            if setting(user, "motion", "preset").is_none() {
                user["motion"]["preset"] = value("expressive");
            }
            if setting(user, "motion", "speed").is_none() {
                user["motion"]["speed"] = value(1.);
            }
        }
        migration
    }

    /// A new choice of layout must not match an old Smart Dock migration
    /// signature when Settings reopens the just-saved file.
    pub(super) fn select_layout(&mut self, user: &mut DocumentMut) {
        if user.get("schema_version").and_then(Item::as_integer) == Some(2) {
            self.android = true;
            document::replace_value(&mut user["schema_version"], value(3));
        }
    }

    pub(super) fn needed(&self) -> bool {
        self.android || self.profile
    }

    pub(super) fn save(&self, path: &Path, original: &str, doc: &DocumentMut) -> io::Result<()> {
        if self.needed() {
            let suffix = if self.profile {
                "pre-profile"
            } else {
                "pre-android"
            };
            let mut backup = path.with_file_name(format!("config.toml.{suffix}"));
            let mut index = 0;
            while backup.exists() && fs::read_to_string(&backup)? != original {
                index += 1;
                backup = path.with_file_name(format!("config.toml.{suffix}.{index}"));
            }
            if !backup.exists() {
                atomic_write(&backup, original)?;
            }
        }
        if fs::read_to_string(path)? != original {
            return Err(io::Error::other("configuration changed during edit; retry"));
        }
        atomic_write(path, &doc.to_string())
    }
}

impl Design {
    /// k = ω². Scale the natural frequency once, after merging and validating
    /// the user's values. Settings continues to edit the unscaled coefficients.
    pub(super) fn tune_motion(&mut self) {
        let m = &mut self.motion;
        let o = &mut self.overview;
        let rate = m.speed;
        let large = (rate * m.large_speed).powi(2);
        m.spatial_stiffness *= rate * rate;
        m.sheet_stiffness *= large;
        m.window_stiffness *= large;
        o.transition_stiffness *= large;
        o.reflow_stiffness *= large;
        o.dismiss_stiffness *= large;
        m.responsive_stiffness *= (rate * m.interaction_speed).powi(2);
        m.effects_stiffness *= (rate * m.effects_speed).powi(2);
        m.ripple_duration /= rate * m.effects_speed;

        for z in [
            &mut m.responsive_damping,
            &mut m.spatial_damping,
            &mut m.sheet_damping,
            &mut m.window_damping,
            &mut o.transition_damping,
            &mut o.reflow_damping,
        ] {
            if *z < 1. && m.bounce != 1. {
                *z = (1. - (1. - *z) * m.bounce).max(0.3);
            }
        }
    }
}
