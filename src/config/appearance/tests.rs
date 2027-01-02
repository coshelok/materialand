use super::*;
use crate::theme::VARIANTS;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!(
            "materialand-appearance-{}-{nonce}",
            std::process::id()
        )))
    }
    fn store(&self) -> AppearanceStore {
        AppearanceStore::at(Some(self.0.join("config.toml")))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const DEFAULTS: Appearance = Appearance {
    dark: false,
    variant: ColorVariant::TonalSpot,
    reduce_motion: false,
};

#[test]
fn android_tile_editor_preserves_unrelated_preferences_and_validates_both_lists() {
    use crate::config::QuickAction::*;
    let fixture = Fixture::new();
    fs::create_dir_all(&fixture.0).unwrap();
    let path = fixture.0.join("config.toml");
    fs::write(
        &path,
        "[android]\ntiles = ['wifi'] # mine\ntile_columns = 1\n[motion]\npreset = 'legacy'\n",
    )
    .unwrap();
    let store = fixture.store();
    let mut writer = AppearanceWriter::new(store.clone());
    writer
        .request(AppearanceEdits {
            tiles: Some(vec![Quiet, Wifi]),
            compact_tiles: Some(vec![NightLight]),
            ..Default::default()
        })
        .unwrap();
    writer
        .request(AppearanceEdits {
            show_timer: Some(false),
            ..Default::default()
        })
        .unwrap();
    drop(writer);
    let contents = fs::read_to_string(&path).unwrap();
    assert!(contents.contains("# mine"));
    assert!(contents.contains("preset = 'legacy'"));
    let saved =
        parse_document(&load_document(&path, DEFAULT_CONFIG.parse().unwrap()).unwrap()).unwrap();
    assert_eq!(saved.android.tiles, [Quiet, Wifi]);
    assert_eq!(saved.android.compact_tiles, [NightLight]);
    assert_eq!(saved.android.tile_columns, 1);
    assert!(!saved.android.show_timer);
    assert!(store
        .save(AppearanceEdits {
            tiles: Some(vec![DarkMode]),
            compact_tiles: Some(vec![Wifi]),
            ..Default::default()
        })
        .is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), contents);
}

#[test]
fn every_mode_and_palette_survives_restart_and_replaces_previous_choices() {
    let fixture = Fixture::new();
    assert_eq!(fixture.store().load(DEFAULTS).unwrap(), DEFAULTS);
    for dark in [true, false] {
        for variant in VARIANTS {
            let chosen = Appearance {
                dark,
                variant,
                reduce_motion: dark,
            };
            fixture.store().save(chosen).unwrap();
            let different_startup_defaults = Appearance {
                dark: !dark,
                reduce_motion: !dark,
                variant: if variant == ColorVariant::Vibrant {
                    ColorVariant::Neutral
                } else {
                    ColorVariant::Vibrant
                },
            };
            assert_eq!(
                fixture.store().load(different_startup_defaults).unwrap(),
                chosen
            );
        }
    }
    let path = fixture.0.join("config.toml");
    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::read_dir(&fixture.0).unwrap().count(),
        1,
        "no temporary files left behind"
    );
}

#[test]
fn partial_preferences_keep_defaults_and_invalid_input_is_not_overwritten() {
    let fixture = Fixture::new();
    fs::create_dir_all(&fixture.0).unwrap();
    let path = fixture.0.join("config.toml");
    fs::write(&path, "[appearance]\nvariant = \"fruit_salad\"\n").unwrap();
    assert_eq!(
        fixture.store().load(DEFAULTS).unwrap(),
        Appearance {
            variant: ColorVariant::FruitSalad,
            ..DEFAULTS
        }
    );
    let invalid = "[appearance]\ntheme = \"invalid\"\n";
    fs::write(&path, invalid).unwrap();
    assert!(fixture.store().load(DEFAULTS).is_err());
    assert!(fixture.store().save(DEFAULTS).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), invalid);
}

#[test]
fn failed_replacement_preserves_destination_and_cleans_temporary_file() {
    let fixture = Fixture::new();
    let destination = fixture.0.join("config.toml");
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("keep"), "existing data").unwrap();
    assert!(fixture.store().save(DEFAULTS).is_err());
    assert_eq!(
        fs::read_to_string(destination.join("keep")).unwrap(),
        "existing data"
    );
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
    assert!(fixture.store().load(DEFAULTS).is_err());
}
