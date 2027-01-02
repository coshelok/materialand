use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Keyboard key repeat as announced to clients through
/// `wl_keyboard.repeat_info`: how long a key must be held before the first
/// repeat, in milliseconds.
pub const KEY_REPEAT_DELAY_MS: i32 = 500;

/// Repeats per second after `KEY_REPEAT_DELAY_MS`. Clients implement the
/// repeat themselves; the compositor only advertises the setting.
pub const KEY_REPEAT_RATE_HZ: i32 = 25;

mod apps;
mod bindings;
mod keyboard;
pub use apps::*;
pub use bindings::*;
pub use keyboard::*;
#[cfg(test)]
mod tests;

mod exec;
use exec::split_exec;
mod terminal;
pub use terminal::*;

mod app_identity;
mod pins;
pub use pins::{pins_path, Pins};
mod workspace;
pub use workspace::{Anchor, Shortcut, Workspace};
mod appearance;
mod storage;
pub use appearance::{
    appearance_path, Appearance, AppearanceEdits, AppearanceStore, AppearanceWriter,
};
mod design;
pub use design::check_file as check_design_file;
pub use design::compact_file as compact_config_file;
pub use design::initialize_file as initialize_design_file;
pub(crate) use design::Wallpaper;
pub use design::{
    built_in_design, default_config_reference, design, initialize_design, install_design,
    preview_motion, settings_document, Design, QuickAction, DEFAULT_CONFIG, DESIGN_GENERATION,
};

/// Run tests which modify the process-wide design in their own test process.
/// No HOME config is read and other tests keep their original layout.
#[cfg(test)]
pub(crate) fn android_test() -> bool {
    const CHILD: &str = "MATERIALAND_ANDROID_FIXTURE";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(std::thread::current().name().unwrap())
            .arg("--include-ignored")
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return false;
    }
    let _ = design();
    let mut next = Design::android_fixture("buttons");
    next.android.language = "en".into();
    install_design(next);
    true
}

pub(crate) mod widgets;
