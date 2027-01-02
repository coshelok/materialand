//! One immutable design snapshot per session; UI preferences share its TOML file.
mod compact;
mod document;
mod profiles;
mod settings;
pub use settings::{preview_motion, settings_document};
mod schema;
mod validation;
use super::{appearance_path, storage::atomic_write};
pub use compact::compact_file;
pub(super) use document::{load_document, parse_document, write_preferences};
pub(crate) use schema::Wallpaper;
pub use schema::{Design, QuickAction};
use std::{fs, io, path::Path, sync::OnceLock};

pub const DEFAULT_CONFIG: &str = include_str!("../../../config/default.toml");
use std::sync::{Arc, RwLock};
static DESIGN: OnceLock<RwLock<Arc<Design>>> = OnceLock::new();
static BUILT_IN: OnceLock<Design> = OnceLock::new();

/// Full reference for a fresh Android layout, independent of the host environment.
pub fn default_config_reference() -> String {
    profiles::inherited(
        &toml_edit::DocumentMut::new(),
        DEFAULT_CONFIG.parse().unwrap(),
    )
    .expect("valid Android profile")
    .to_string()
}

pub fn built_in_design() -> &'static Design {
    BUILT_IN.get_or_init(|| toml_edit::de::from_str(DEFAULT_CONFIG).expect("valid built-in design"))
}

pub fn design() -> Arc<Design> {
    // Tests and standalone algorithms use built-in values without touching HOME.
    DESIGN
        .get_or_init(|| {
            RwLock::new(Arc::new({
                #[cfg(test)]
                {
                    let mut fixture = Design::default();
                    fixture.navigation.mode = "tablet".into();
                    fixture
                }
                #[cfg(not(test))]
                {
                    profiles::android_defaults()
                }
            }))
        })
        .read()
        .unwrap()
        .clone()
}

/// Publish an already resolved snapshot. Style edits clone this snapshot.
pub fn install_design(next: Design) {
    *DESIGN.get().expect("initialized design").write().unwrap() = Arc::new(next);
    DESIGN_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
pub static DESIGN_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
impl Default for Design {
    fn default() -> Self {
        built_in_design().clone()
    }
}

/// Called before fonts, windows, devices or animations are created.
pub fn initialize_design() {
    let Some(path) = appearance_path() else {
        return;
    };
    let loaded = load_or_create(&path);
    let design = match loaded {
        Ok(mut design) => {
            if let Err(error) = design.prepare_wallpaper() {
                tracing::warn!(%error, "cannot load wallpaper, using built-in fallback");
            }
            design
        }
        Err(error) => {
            tracing::warn!(path=%path.display(), %error, "could not load design; using built-in defaults");
            profiles::android_defaults()
        }
    };
    if DESIGN.set(RwLock::new(Arc::new(design))).is_err() {
        tracing::warn!("design was already initialized");
    }
}

impl Design {
    fn prepare_wallpaper(&mut self) -> io::Result<()> {
        if self.android.wallpaper == "image"
            || (self.appearance.seed.is_empty() && !self.appearance.wallpaper.is_empty())
        {
            self.image = Some(Arc::new(crate::theme::WallpaperImage::load(Path::new(
                &self.appearance.wallpaper,
            ))?));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn smart_dock_fixture() -> Self {
        profiles::fixture("[navigation]\nmode = 'smart_dock'")
    }

    #[cfg(test)]
    pub(crate) fn android_fixture(navigation: &str) -> Self {
        profiles::fixture(&format!("[android]\nnavigation = '{navigation}'"))
    }
}

fn load_or_create(path: &Path) -> io::Result<Design> {
    let _guard = super::storage::config_lock(path)?;
    if !path.exists() {
        let doc = document::initial_document(path, document::startup_defaults())?;
        let design = profiles::resolve(&doc, document::startup_defaults())?.1;
        atomic_write(path, &doc.to_string())?;
        return Ok(design);
    }
    let original = fs::read_to_string(path)?;
    let mut doc = original
        .parse::<toml_edit::DocumentMut>()
        .map_err(invalid)?;
    let migration = profiles::Migration::prepare(&mut doc);
    let design = profiles::resolve(&doc, document::startup_defaults())?.1;
    if migration.needed() {
        migration.save(path, &original, &doc)?;
    }
    Ok(design)
}

/// Create an annotated file without acquiring a display or a seat.
pub fn initialize_file() -> io::Result<()> {
    let path = appearance_path().ok_or_else(|| io::Error::other("no configuration directory"))?;
    load_or_create(&path)?;
    println!("Design configuration: {}", path.display());
    Ok(())
}

pub fn check_file() -> io::Result<()> {
    let Some(path) = appearance_path() else {
        return Err(io::Error::other("no configuration directory"));
    };
    let doc = load_document(&path, document::startup_defaults())?;
    parse_document(&doc)?;
    println!("Valid design configuration: {}", path.display());
    Ok(())
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests;
