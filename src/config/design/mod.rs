//! One immutable design snapshot per session; UI preferences share its TOML file.
mod compact;
mod document;
mod settings;
pub use settings::settings_document;
mod schema;
mod validation;
use super::{appearance_path, storage::atomic_write};
pub use compact::compact_file;
pub(super) use document::{load_document, parse_document, write_preferences};
pub use schema::{Design, QuickAction};
use std::{fs, io, path::Path, sync::OnceLock};

pub const DEFAULT_CONFIG: &str = include_str!("../../../config/default.toml");
use std::sync::{Arc, RwLock};
static DESIGN: OnceLock<RwLock<Arc<Design>>> = OnceLock::new();
static BUILT_IN: OnceLock<Design> = OnceLock::new();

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
                    Design::default()
                }
            }))
        })
        .read()
        .unwrap()
        .clone()
}

pub fn install_design(mut next: Design) {
    next.apply_visual_profile();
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
    let mut design = match loaded {
        Ok(design) => design,
        Err(error) => {
            tracing::warn!(path=%path.display(), %error, "could not load design; using built-in defaults");
            Design::default()
        }
    };
    design.apply_visual_profile();
    if DESIGN.set(RwLock::new(Arc::new(design))).is_err() {
        tracing::warn!("design was already initialized");
    }
}

impl Design {
    /// A complete tablet stylesheet; legacy full config files otherwise freeze
    /// every metric at the version that originally generated them. Custom keeps
    /// those individual overrides. Neither path rewrites the user's file.
    fn apply_visual_profile(&mut self) {
        if self.navigation.mode == "smart_dock" {
            self.dock.height = self.smart_dock.height;
            self.dock.margin = 0.0;
            self.dock.icon_size = self.smart_dock.icon_size;
            self.dock.glyph_size = self.smart_dock.icon_size * 0.64;
            self.dock.padding = 10.0;
            self.dock.gap = self.smart_dock.gap;
            self.statusbar.height = self.smart_dock.height;
            self.statusbar.padding = 6.0;
            return;
        }
        if self.navigation.mode != "tablet" || self.navigation.visual_profile != "pixel_tablet_2025"
        {
            return;
        }
        let base = built_in_design();
        self.home = base.home.clone();
        self.launcher = base.launcher.clone();
        self.dock = base.dock.clone();
        let themed_icons = self.apps.themed_icons;
        self.apps = base.apps.clone();
        self.apps.themed_icons = themed_icons;
        self.shade = base.shade.clone();
        self.quick_settings = base.quick_settings.clone();
        self.statusbar = base.statusbar.clone();
        self.calendar = base.calendar.clone();
        self.app_menu = base.app_menu.clone();
        self.overview.grid_threshold = base.overview.grid_threshold;
        self.overview.grid_columns = base.overview.grid_columns;
        self.overview.grid_rows = base.overview.grid_rows;
        self.overview.card_radius = base.overview.card_radius;
        self.overview.app_header_height = base.overview.app_header_height;
        self.overview.card_width = base.overview.card_width;
        self.overview.card_height = base.overview.card_height;
        self.overview.gap = base.overview.gap;
        self.overview.margin = base.overview.margin;
        self.overview.header_height = base.overview.header_height;
        self.overview.footer_height = base.overview.footer_height;
    }
}

fn load_or_create(path: &Path) -> io::Result<Design> {
    let _guard = super::storage::config_lock(path)?;
    let doc = load_document(path, document::startup_defaults())?;
    let mut design = parse_document(&doc)?;
    if path.exists() {
        let original = fs::read_to_string(path)?;
        let mut user = original
            .parse::<toml_edit::DocumentMut>()
            .map_err(invalid)?;
        if user
            .get("schema_version")
            .and_then(|v| v.as_integer())
            .unwrap_or(1)
            == 1
        {
            let backup = path.with_file_name("config.toml.pre-smart-dock");
            if !backup.exists() {
                super::storage::atomic_write(&backup, &original)?;
            }
            document::migrate_palette(&mut user);
            user["schema_version"] = toml_edit::value(2);
            if design.navigation.mode == "tablet" {
                user["navigation"]["mode"] = toml_edit::value("smart_dock");
                design.navigation.mode = "smart_dock".into();
            }
            atomic_write(path, &user.to_string())?;
            design.schema_version = 2;
        }
    }
    if !path.exists() {
        atomic_write(path, &doc.to_string())?;
    }
    Ok(design)
}

/// Create a complete commented file without acquiring a display or a seat.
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
