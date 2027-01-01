//! Read/modify/write a single validated setting without discarding comments.
use super::*;
use toml_edit::{DocumentMut, Item, Table, Value};
pub fn settings_document(
    key: Option<&str>,
    literal: Option<&str>,
    prepare: impl FnOnce(&Design) -> io::Result<()>,
) -> io::Result<(String, Design)> {
    let path = appearance_path().ok_or_else(|| invalid("no configuration directory"))?;
    let _guard = super::super::storage::config_lock(&path)?;
    edit_with(&path, key, literal, prepare)
}

/// Preview uses the same inheritance and timing model as Apply. The proposed
/// preset only exists in memory. An invalid proposal never touches storage.
pub fn preview_motion(preset: &str) -> io::Result<Design> {
    let path = appearance_path().ok_or_else(|| invalid("no configuration directory"))?;
    preview_at(&path, preset)
}

pub(super) fn preview_at(path: &Path, preset: &str) -> io::Result<Design> {
    let mut doc = fs::read_to_string(path)?
        .parse::<DocumentMut>()
        .map_err(invalid)?;
    profiles::Migration::prepare(&mut doc);
    if !doc.contains_key("motion") {
        doc["motion"] = Item::Table(Table::new());
    }
    doc["motion"]
        .as_table_like_mut()
        .ok_or_else(|| invalid("expected motion table"))?
        .insert("preset", toml_edit::value(preset));
    profiles::resolve(&doc, document::startup_defaults()).map(|(_, design)| design)
}

#[cfg(test)]
pub(super) fn edit(
    path: &Path,
    key: Option<&str>,
    literal: Option<&str>,
) -> io::Result<(String, Design)> {
    edit_with(path, key, literal, |_| Ok(()))
}

pub(super) fn edit_with(
    path: &Path,
    key: Option<&str>,
    literal: Option<&str>,
    prepare: impl FnOnce(&Design) -> io::Result<()>,
) -> io::Result<(String, Design)> {
    let original = fs::read_to_string(path)?;
    let mut doc = original.parse::<DocumentMut>().map_err(invalid)?;
    let mut migration = profiles::Migration::prepare(&mut doc);
    if let Some(key) = key {
        if key == "navigation.mode" {
            migration.select_layout(&mut doc);
        }
        let mut segments = key.split('.').peekable();
        let mut table = doc.as_item_mut();
        if key == "schema_version" || !key.contains('.') {
            return Err(invalid("expected section.key"));
        }
        while let Some(segment) = segments.next() {
            if segment.is_empty() {
                return Err(invalid("empty setting key"));
            }
            if segments.peek().is_none() {
                let section = table
                    .as_table_like_mut()
                    .ok_or_else(|| invalid("expected a table"))?;
                if let Some(raw) = literal {
                    let mut value = raw.parse::<Value>().map_err(invalid)?;
                    if let Some(old) = section.get(segment).and_then(Item::as_value) {
                        *value.decor_mut() = old.decor().clone();
                    }
                    section.insert(segment, Item::Value(value));
                } else {
                    section.remove(segment);
                }
            } else {
                let section = table
                    .as_table_like_mut()
                    .ok_or_else(|| invalid("expected a table"))?;
                if !section.contains_key(segment) {
                    section.insert(segment, Item::Table(Table::new()));
                }
                table = section.get_mut(segment).unwrap();
            }
        }
    }
    let (mut resolved, mut design) = profiles::resolve(&doc, document::startup_defaults())?;
    if key.is_some() {
        // Decode on the settings listener, never on a frame tick. A failed
        // change to an image must leave the active snapshot and file intact.
        let active = super::design();
        if key != Some("appearance.wallpaper")
            && active.appearance.wallpaper == design.appearance.wallpaper
        {
            design.image = active.image.clone();
        }
        if key == Some("appearance.wallpaper") && !design.appearance.wallpaper.is_empty() {
            design.image = Some(Arc::new(crate::theme::WallpaperImage::load(Path::new(
                &design.appearance.wallpaper,
            ))?));
        }
        if design.image.is_none() {
            if let Err(error) = design.prepare_wallpaper() {
                if matches!(
                    key,
                    Some("appearance.wallpaper" | "android.wallpaper" | "appearance.seed")
                ) {
                    return Err(error);
                }
                tracing::warn!(%error,"wallpaper unavailable");
            }
        }
        // A resource needed by the new design may fail to load. Keep the
        // current file and the published design in sync if that happens.
        prepare(&design)?;
        migration.save(path, &original, &doc)?;
    }
    // Older files can keep their timing curves on disk. Only advertise active
    // controls in Settings and its cross-section search.
    resolved.remove("easing");
    if let Some(motion) = resolved["motion"].as_table_like_mut() {
        motion.remove("theme_duration");
        motion.remove("reveal_duration");
    }
    Ok((resolved.to_string(), design))
}
