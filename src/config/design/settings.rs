//! Read/modify/write a single validated setting without discarding comments.
use super::*;
use toml_edit::{DocumentMut, Item, Table, Value};
pub fn settings_document(key: Option<&str>, literal: Option<&str>) -> io::Result<(String, Design)> {
    let path = appearance_path().ok_or_else(|| invalid("no configuration directory"))?;
    let _guard = super::super::storage::config_lock(&path)?;
    let mut doc = fs::read_to_string(&path)?
        .parse::<DocumentMut>()
        .map_err(invalid)?;
    document::migrate_palette(&mut doc);
    if let Some(key) = key {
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
    let mut resolved = document::startup_defaults();
    document::merge(resolved.as_table_mut(), doc.as_table());
    let design = parse_document(&resolved)?;
    if key.is_some() {
        atomic_write(&path, &doc.to_string())?;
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
