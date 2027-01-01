//! User widgets are local data. No executable fields, network or file polling.
use super::storage::{atomic_write, config_lock};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub const LIMIT: usize = 32;
pub const BUILTINS: [&str; 6] = ["clock", "analog", "date", "focus", "player", "battery"];

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Primary,
    Secondary,
    Tertiary,
    Surface,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub tone: Tone,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub id: String,
    pub page: usize,
    /// Position within the available travel, independent of display resolution.
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    /// None restores the layout inherited from the active design.
    slots: Option<Vec<Slot>>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn validate(slots: &[Slot]) -> io::Result<()> {
    if slots.len() > LIMIT
        || slots.iter().enumerate().any(|(i, s)| {
            !valid_id(&s.id)
                || s.page > 4096
                || !(0.0..=1.).contains(&s.x)
                || !(0.0..=1.).contains(&s.y)
                || !(0.65..=1.65).contains(&s.scale)
                || slots[..i].iter().any(|other| other.id == s.id)
        })
    {
        return Err(io::Error::other("Invalid widget positions or duplicate ID"));
    }
    Ok(())
}

fn read(path: &Path) -> io::Result<String> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Expected a regular widget file"));
    }
    let mut buf = String::new();
    file.take(16385).read_to_string(&mut buf)?;
    if buf.len() > 16384 {
        return Err(io::Error::other("Widget file exceeds 16 KiB"));
    }
    Ok(buf)
}

fn current(path: &Path) -> io::Result<Option<String>> {
    match read(path) {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Default)]
pub struct Store {
    path: Option<PathBuf>,
    original: Option<String>,
    pub slots: Option<Vec<Slot>>,
    pub catalog: Vec<(String, Definition)>,
}

impl Store {
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let original = current(&path)?;
        let slots = if let Some(raw) = &original {
            let doc: Document = serde_json::from_str(raw).map_err(io::Error::other)?;
            if doc.version != 1 {
                return Err(io::Error::other("Unsupported widget layout version"));
            }
            validate(doc.slots.as_deref().unwrap_or_default())?;
            doc.slots
        } else {
            None
        };
        let mut result = Self {
            path: Some(path),
            original,
            slots,
            catalog: vec![],
        };
        result.reload();
        Ok(result)
    }

    pub fn reload(&mut self) {
        let Some(path) = &self.path else { return };
        self.catalog.clear();
        let Ok(files) = path.with_file_name("widgets").read_dir() else {
            return;
        };
        let mut files: Vec<_> = files
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|s| s == "json"))
            .take(128)
            .collect();
        files.sort();
        for path in files {
            let Some(name) = path.file_stem().and_then(|n| n.to_str()) else {
                continue;
            };
            if !valid_id(name) || BUILTINS.contains(&name) {
                continue;
            }
            match read(&path)
                .and_then(|s| serde_json::from_str::<Definition>(&s).map_err(io::Error::other))
            {
                Ok(d)
                    if !d.title.trim().is_empty()
                        && d.title.chars().count() <= 48
                        && d.text.chars().count() <= 160
                        && d.icon.len() <= 64
                        && !d.title.chars().chain(d.text.chars()).any(char::is_control) =>
                {
                    self.catalog.push((name.to_owned(), d));
                    if self.catalog.len() >= LIMIT {
                        break;
                    }
                }
                _ => tracing::warn!(?path, "Ignoring invalid widget definition"),
            }
        }
    }

    pub fn save(&mut self, slots: Option<Vec<Slot>>) -> io::Result<()> {
        validate(slots.as_deref().unwrap_or_default())?;
        if let Some(path) = &self.path {
            let _guard = config_lock(path)?;
            if current(path)? != self.original {
                return Err(io::Error::other("Widget layout changed on disk"));
            }
            let raw = serde_json::to_string_pretty(&Document {
                version: 1,
                slots: slots.clone(),
            })
            .map_err(io::Error::other)?;
            atomic_write(path, &raw)?;
            self.original = Some(raw);
        }
        self.slots = slots;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widget_layout_is_reversible_and_rejects_bad_data_and_stale_edits() {
        let dir = std::env::temp_dir().join(format!(
            "materialand-board-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("widgets.json");
        std::fs::create_dir(dir.join("widgets")).unwrap();
        std::fs::write(
            dir.join("widgets/agenda.json"),
            r#"{"title":"Today","text":"{date}"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("widgets/bad.json"),
            r#"{"title":"bad","text":"x","command":"ignored"}"#,
        )
        .unwrap();
        let mut store = Store::load(path.clone()).unwrap();
        assert_eq!(store.catalog.len(), 1);
        let s = Slot {
            id: "agenda".into(),
            page: 2,
            x: 0.23,
            y: 0.75,
            scale: 1.2,
        };
        store.save(Some(vec![s.clone()])).unwrap();
        assert_eq!(
            Store::load(path.clone()).unwrap().slots.unwrap(),
            std::slice::from_ref(&s)
        );
        assert!(store.save(Some(vec![s.clone(), s.clone()])).is_err());
        assert!(store
            .save(Some(vec![Slot {
                scale: f32::NAN,
                ..s
            }]))
            .is_err());
        store.save(None).unwrap();
        assert_eq!(Store::load(path.clone()).unwrap().slots, None);
        std::fs::write(&path, "broken").unwrap();
        assert!(Store::load(path.clone()).is_err());
        assert!(store.save(None).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "broken");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
