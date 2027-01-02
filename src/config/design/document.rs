//! Merge partial TOML, migrate legacy appearance and preserve user formatting.
use super::*;
use crate::config::AppearanceEdits;
use crate::theme::{parse_seed, ColorVariant};
use std::path::Path;
use toml_edit::{value, DocumentMut, Item, Table, TableLike};

pub(super) fn replace_value(target: &mut Item, mut replacement: Item) {
    if let (Some(old), Some(new)) = (target.as_value(), replacement.as_value_mut()) {
        *new.decor_mut() = old.decor().clone();
    }
    *target = replacement;
}

pub(super) fn migrate_palette(doc: &mut DocumentMut) {
    let Some(table) = doc.get_mut("appearance").and_then(Item::as_table_like_mut) else {
        return;
    };
    if let Some(old) = table.remove("dms_mode") {
        if !table.contains_key("color_mode") {
            table.insert("color_mode", old);
        }
    }
    if let Some(source) = table.get_mut("palette_source") {
        if source.as_str() == Some("dms") {
            replace_value(source, value("system"));
        }
        // Replace the hint from the old template, keeping custom comments.
        if let Some(value) = source.as_value_mut() {
            if let Some(suffix) = value.decor().suffix().and_then(|s| s.as_str()) {
                if suffix.trim() == "# dms or local" {
                    let updated = suffix.replace("dms", "system");
                    value.decor_mut().set_suffix(updated);
                }
            }
        }
    }
}

pub(super) fn startup_defaults() -> DocumentMut {
    let mut doc = DEFAULT_CONFIG
        .parse::<DocumentMut>()
        .expect("built-in TOML");
    if let Ok(directory) = std::env::var("MATERIALAND_FONT_DIR") {
        replace_value(&mut doc["fonts"]["directory"], value(directory));
    }
    if let Ok(mode) = std::env::var("MATERIALAND_THEME") {
        if matches!(mode.as_str(), "light" | "dark") {
            replace_value(&mut doc["appearance"]["theme"], value(mode));
        }
    }
    if let Ok(variant) = std::env::var("MATERIALAND_VARIANT") {
        if let Some(variant) = ColorVariant::from_name(&variant) {
            replace_value(&mut doc["appearance"]["variant"], value(variant.name()));
        }
    }
    if let Ok(seed) = std::env::var("MATERIALAND_SEED") {
        if parse_seed(&seed).is_some() {
            replace_value(&mut doc["appearance"]["seed"], value(seed));
            return doc;
        }
    }
    if let Ok(wallpaper) = std::env::var("MATERIALAND_WALLPAPER") {
        replace_value(&mut doc["appearance"]["seed"], value(""));
        replace_value(&mut doc["appearance"]["wallpaper"], value(wallpaper));
    }
    doc
}

pub(in crate::config) fn load_document(
    path: &Path,
    defaults: DocumentMut,
) -> io::Result<DocumentMut> {
    let doc = match fs::read_to_string(path) {
        Ok(text) => {
            let mut doc = text.parse::<DocumentMut>().map_err(invalid)?;
            profiles::Migration::prepare(&mut doc);
            doc
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            initial_document(path, defaults.clone())?
        }
        Err(error) => return Err(error),
    };
    profiles::merged(&doc, defaults)
}

pub(super) fn initial_document(path: &Path, mut defaults: DocumentMut) -> io::Result<DocumentMut> {
    profiles::omit_inherited(&mut defaults, false);
    // Migration never deletes or rewrites the old preference file.
    match fs::read_to_string(path.with_file_name("appearance")) {
        Ok(text) => {
            for line in text.lines() {
                let Some((key, val)) = line.split_once('=') else {
                    continue;
                };
                match key.trim() {
                    "theme" if matches!(val.trim(), "dark" | "light") => {
                        replace_value(&mut defaults["appearance"]["theme"], value(val.trim()))
                    }
                    "variant" => {
                        if let Some(variant) = ColorVariant::from_name(val) {
                            replace_value(
                                &mut defaults["appearance"]["variant"],
                                value(variant.name()),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(defaults)
}

pub(super) fn merge(base: &mut dyn TableLike, overrides: &dyn TableLike) {
    for (key, replacement) in overrides.iter() {
        match (
            base.get_mut(key).and_then(Item::as_table_like_mut),
            replacement.as_table_like(),
        ) {
            (Some(target), Some(table)) => merge(target, table),
            _ => {
                base.insert(key, replacement.clone());
            }
        }
    }
}

pub(in crate::config) fn parse_document(doc: &DocumentMut) -> io::Result<Design> {
    let mut design: Design = toml_edit::de::from_str(&doc.to_string()).map_err(invalid)?;
    validation::validate(&design, doc)?;
    design.tune_motion();
    let t = &mut design.typography;
    for style in [
        &mut t.title_medium,
        &mut t.headline_small,
        &mut t.title_small,
        &mut t.label_large,
        &mut t.label_medium,
        &mut t.label_small,
        &mut t.body_large,
        &mut t.body_medium,
        &mut t.body_small,
        &mut t.focused_title,
    ] {
        style.size *= design.fonts.scale;
        style.line_height *= design.fonts.scale;
        style.tracking *= design.fonts.scale;
    }
    Ok(design)
}

pub(in crate::config) fn write_preferences(
    path: &Path,
    edits: impl Into<AppearanceEdits>,
) -> io::Result<()> {
    let edits = edits.into();
    let _guard = super::super::storage::config_lock(path)?;
    let original = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let mut doc = match &original {
        Some(text) => text.parse::<DocumentMut>().map_err(invalid)?,
        None => initial_document(path, startup_defaults())?,
    };
    let migration = profiles::Migration::prepare(&mut doc);
    profiles::resolve(&doc, startup_defaults())?;
    let actions = |list: Option<Vec<QuickAction>>| {
        list.map(|items| {
            serde::Serialize::serialize(&items, toml_edit::ser::ValueSerializer::new())
                .map(Item::Value)
                .map_err(invalid)
        })
        .transpose()
    };
    for (table, key, setting) in [
        ("android", "tiles", actions(edits.tiles)?),
        ("android", "compact_tiles", actions(edits.compact_tiles)?),
        ("android", "wallpaper", edits.wallpaper.map(value)),
        ("android", "clock", edits.clock.map(value)),
        ("android", "show_timer", edits.show_timer.map(value)),
        ("android", "show_player", edits.show_player.map(value)),
        ("appearance", "color_mode", edits.color_mode.map(value)),
        (
            "appearance",
            "palette_source",
            edits.palette_source.map(value),
        ),
    ] {
        if let Some(setting) = setting {
            if !doc.as_table().contains_key(table) {
                doc.as_table_mut().insert(table, Item::Table(Table::new()));
            }
            replace_value(&mut doc[table][key], setting);
        }
    }

    if let Some(appearance) = edits.appearance {
        if !doc.as_table().contains_key("appearance") {
            doc.as_table_mut()
                .insert("appearance", Item::Table(Table::new()));
        }
        for (key, val) in [
            (
                "theme",
                value(if appearance.dark { "dark" } else { "light" }),
            ),
            ("variant", value(appearance.variant.name())),
            ("reduce_motion", value(appearance.reduce_motion)),
        ] {
            replace_value(&mut doc["appearance"][key], val);
        }
    }
    profiles::resolve(&doc, startup_defaults())?;
    if let Some(original) = original {
        migration.save(path, &original, &doc)
    } else {
        atomic_write(path, &doc.to_string())
    }
}
