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
                    let mut layout = Design::default();
                    layout.apply_visual_profile();
                    layout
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
    #[cfg(test)]
    pub(crate) fn smart_dock_fixture() -> Self {
        let mut layout = Self::default();
        layout.navigation.mode = "smart_dock".into();
        layout
    }

    /// A complete tablet stylesheet; legacy full config files otherwise freeze
    /// every metric at the version that originally generated them. Custom keeps
    /// those individual overrides. Neither path rewrites the user's file.
    fn apply_visual_profile(&mut self) {
        if self.navigation.mode == "android" {
            // System bars share a single safe area with maximized clients.
            self.statusbar.height = 36.;
            self.statusbar.padding = 26.;
            self.statusbar.font_size = 16.;
            self.statusbar.clock_width = 56.;
            self.statusbar.battery_width = 66.;
            self.statusbar.item_width = 30.;
            self.statusbar.icon_size = 19.;
            self.dock.height = 84.;
            self.dock.margin = if self.android.navigation == "buttons" {
                60.
            } else {
                34.
            };
            self.dock.padding = 16.;
            self.dock.icon_size = 60.;
            self.dock.glyph_size = 32.;
            self.dock.gap = 16.;
            self.home.max_width = 1584.;
            self.home.max_rows = 3;
            self.home.max_columns = 8;
            self.home.top_gap = 24.;
            self.home.margin_x = 64.;
            self.home.cell_height = 136.;
            self.home.footer_height = 120.;
            self.home.bottom_gap = 18.;
            self.home.cell_width = 150.;
            self.home.search_width = 620.;
            self.home.search_height = 64.;
            self.launcher.fullscreen = true;
            self.launcher.width = 1620.;
            self.launcher.tile_size = 128.;
            self.launcher.grid_gap = 20.;
            self.launcher.search_height = 64.;
            self.launcher.search_inset_y = 22.;
            self.launcher.search_inset_x = 16.;
            self.launcher.search_label_x = 64.;
            self.launcher.search_icon_x = 33.;
            self.launcher.search_icon_size = 26.;
            self.launcher.grid_header_height = 96.;
            self.launcher.grid_padding = 54.;
            self.launcher.bottom_padding = if self.android.navigation == "buttons" {
                68.
            } else {
                38.
            };
            self.launcher.shadow_spread = 0.;
            self.launcher.shadow_extra_padding = 0.;
            self.launcher.max_columns = 9;
            self.apps.icon_center_y = 40.;
            self.apps.medallion_radius = 34.;
            self.apps.label_y = 82.;
            self.apps.glyph_size = 36.;
            self.overview.card_width = 1180.;
            self.overview.card_height = 640.;
            self.overview.card_radius = 32.;
            self.overview.gap = 28.;
            self.overview.side_scale = 0.885;
            self.overview.side_offset = 0.;
            self.overview.scrim_alpha = 0.57;
            self.quick_settings.chip_height = 64.;
            self.shade.fullscreen = true;
            self.shade.width = 1464.;
            self.shade.height = 722.;
            self.shade.margin = 32.;
            self.shade.wide_threshold = 900.;
            self.shade.header_button_width = 56.;
            self.shade.clock_size = 48.;
            self.shade.clock_line_height = 54.;
            self.shade.brightness_y = 112.;
            self.shade.brightness_height = 58.;
            self.shade.brightness_icon_x = 29.;
            self.shade.header_height = 260.;
            self.shade.tile_label_x = 88.;
            self.quick_settings.padding = 24.;
            self.quick_settings.title_y = 15.;
            self.quick_settings.subtitle_y = 74.;
            self.quick_settings.icon_x = 44.;
            self.quick_settings.icon_size = 28.;
            self.quick_settings.tile_height = 120.;
            self.quick_settings.tile_gap = 14.;
            return;
        }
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
        let version = user
            .get("schema_version")
            .and_then(|v| v.as_integer())
            .unwrap_or(1);
        // Upgrade the old generated profile once. Honor an explicit compact
        // layout override, a custom profile and any subsequent layout choice.
        let generated = user
            .get("navigation")
            .and_then(|table| table.get("visual_profile"))
            .and_then(|item| item.as_str())
            == Some("pixel_tablet_2025");
        let adopt_android = (version == 1 && design.navigation.mode == "tablet")
            || (version < 3 && generated && design.navigation.mode == "smart_dock");
        if version == 1 || adopt_android {
            let backup = path.with_file_name("config.toml.pre-android");
            if !backup.exists() {
                super::storage::atomic_write(&backup, &original)?;
            }
            document::migrate_palette(&mut user);
            document::replace_value(&mut user["schema_version"], toml_edit::value(3));
            if adopt_android {
                document::replace_value(
                    &mut user["navigation"]["mode"],
                    toml_edit::value("android"),
                );
                design.navigation.mode = "android".into();
            }
            atomic_write(path, &user.to_string())?;
            design.schema_version = 3;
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
