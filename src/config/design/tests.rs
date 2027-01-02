use super::*;
use crate::{
    config::{Appearance, AppearanceStore},
    theme::ColorVariant,
};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use toml_edit::DocumentMut;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("materialand-design-{}-{nonce}", std::process::id()));
        fs::create_dir_all(root.join("materialand")).unwrap();
        Self(root)
    }
    fn path(&self) -> PathBuf {
        self.0.join("materialand/config.toml")
    }
    fn write(&self, text: &str) {
        fs::write(self.path(), text).unwrap();
    }
    fn read(&self) -> Design {
        parse_document(&load_document(&self.path(), defaults()).unwrap()).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn defaults() -> DocumentMut {
    DEFAULT_CONFIG.parse().unwrap()
}

#[test]
fn built_in_document_is_valid_and_partial_tables_inherit_defaults() {
    parse_document(&defaults()).unwrap();
    let fixture = Fixture::new();
    fixture
        .write("dock = { height = 100 }\n[typography.body_medium]\nsize = 17\nline_height = 24\n");
    let d = fixture.read();
    assert_eq!(d.dock.height, 100.0);
    assert_eq!(d.dock.icon_size, 60.);
    assert_eq!(d.typography.body_medium.size, 17.0);
    assert_eq!(
        d.typography.body_medium.kind,
        built_in_design().typography.body_medium.kind
    );
}

#[test]
fn compact_configuration_preserves_every_custom_value_and_numeric_equivalence() {
    let fixture = Fixture::new();
    let mut doc = defaults();
    doc["motion"].as_table_mut().unwrap().remove("preset");
    document::merge(
        doc.as_table_mut(),
        include_str!("../../../config/legacy-motion.toml")
            .parse::<DocumentMut>()
            .unwrap()
            .as_table(),
    );
    doc["appearance"]["theme"] = toml_edit::value("dark");
    doc["appearance"]["variant"] = toml_edit::value("Neutral");
    doc["calendar"]["height"] = toml_edit::value(380);
    doc["calendar"]["grid_padding"] = toml_edit::value(10);
    doc["calendar"]["min_row_height"] = toml_edit::value(30);
    doc["dock"]["height"] = toml_edit::value(built_in_design().dock.height as i64);
    doc["input"]["touchpad"]["invert_scroll"] = toml_edit::value(true);
    doc["colors"]["dark"]["primary"] = toml_edit::value("#112233");
    fixture.write(&doc.to_string());
    let before = fixture.read();
    let compact = compact::compact_document(&doc).to_string();
    assert!(compact.lines().count() < 40, "{compact}");
    assert!(!compact.contains("[dock]") && !compact.contains("[motion]"));
    assert!(compact.contains("invert_scroll = true"));
    fixture.write(&compact);
    assert_eq!(fixture.read(), before);
}

#[test]
fn initialization_and_ui_saves_create_full_commented_files_and_migrate_preferences() {
    let fixture = Fixture::new();
    fs::write(
        fixture.path().with_file_name("appearance"),
        "theme=dark\nvariant=Vibrant\n",
    )
    .unwrap();
    load_or_create(&fixture.path()).unwrap();
    let text = fs::read_to_string(fixture.path()).unwrap();
    assert!(text.contains("[motion]") && text.contains("[typography.body_medium]"));
    assert!(text.contains("# Spring stiffness") && text.contains("# Font size"));
    assert!(text.contains("[input.touchpad]") && text.contains("invert_scroll = false"));
    assert_eq!(fixture.read().appearance.variant, "Vibrant");
    AppearanceStore::at(Some(fixture.path()))
        .save(Appearance {
            dark: false,
            variant: ColorVariant::Neutral,
            reduce_motion: true,
        })
        .unwrap();
    let saved = fs::read_to_string(fixture.path()).unwrap();
    assert!(saved.contains("# Initial mode:") && saved.contains("# Palette:"));
    assert!(saved.contains("# true snaps animations") && saved.contains("[motion]"));
    assert_eq!(fixture.read().appearance.theme, "light");
    assert!(fixture.read().appearance.reduce_motion);
    load_or_create(&fixture.path()).unwrap();
    assert_eq!(fs::read_to_string(fixture.path()).unwrap(), saved);
    let second = Fixture::new();
    AppearanceStore::at(Some(second.path()))
        .save(Appearance {
            dark: true,
            variant: ColorVariant::Neutral,
            reduce_motion: false,
        })
        .unwrap();
    let text = fs::read_to_string(second.path()).unwrap();
    assert!(text.contains("[motion]") && text.contains("[typography.body_medium]"));
    assert!(text.contains("# Font size") && text.contains("# Palette:"));
    assert_eq!(second.read().appearance.theme, "dark");
}

#[test]
fn malformed_unknown_and_unsafe_values_are_rejected_without_panics() {
    let fixture = Fixture::new();
    for text in [
        "[dock",
        "unknown = 4",
        "[dock]\nheigth = 64",
        "dock = false",
        "[dock]\nheight = -1",
        "[dock]\nheight = nan",
        "[home]\ncell_width = 0",
        "[home]\ncell_height = 0",
        "[launcher]\ntile_size = 0",
        "[window]\ncascade_count = 0",
        "[window]\ncascade_count = 100000",
        "[motion]\nspatial_stiffness = inf",
        "[motion]\neffects_damping = 0.4",
        "[shadow]\ninner_alpha = 0.9\nouter_alpha = 0.9",
        "[shadow]\nlayers = 0",
        "[cursor]\nsize = 1000",
        "[cursor]\nfill_dark = 'oops'",
        "[calendar]\nmin_row_height = 35\nmax_row_height = 10",
        "[easing]\nstandard_decelerate = [2,0,0,1]",
        "[wallpaper]\nglow_one = [0,0,-1,1]",
        "[colors.dark]\nunknown_role = '#112233'",
        "[colors.dark]\nprimary = '#xyzxyz'",
        "[typography.body_medium]\nline_height = 2",
        "[navigation]\nmode = 'phone'",
        "[navigation]\nwidth = 100\nheight = 44",
        "[split]\nhandle_width = 30\ndivider_width = 12",
        "[drag]\nthreshold = 0",
        "[drag]\npage_delay = 0.01",
        "[shade]\nwidth = 0",
        "[statusbar]\nheight = 12\nicon_size = 18",
        "[input.touchpad]\ntap_to_click = 'yes'",
        "[overview]\ncard_width = nan",
        "[overview]\ntransition_stiffness = 0",
        "[overview]\ntransition_damping = 0.1",
        "[overview]\ndismiss_damping = 0.8",
        "[overview]\nreflow_stiffness = 0",
        "[overview]\nclose_response_timeout = 0",
        "[split]\ndivider_hit_width = 2",
        "[appearance]\ntheme = 'auto'",
        "[appearance]\nvariant = 'invalid'",
        "schema_version = 999",
    ] {
        fixture.write(text);
        let result =
            load_document(&fixture.path(), defaults()).and_then(|doc| parse_document(&doc));
        assert!(result.is_err(), "accepted invalid configuration: {text}");
        assert_eq!(fs::read_to_string(fixture.path()).unwrap(), text);
    }
}

#[test]
fn saving_ui_choices_preserves_partial_layout_color_settings_and_comments() {
    let fixture = Fixture::new();
    fixture.write("# My desktop\n[dock]\nheight = 96 # roomy dock\n[colors.dark]\nprimary = '#123456'\n[appearance]\ntheme = 'light' # keep this comment\n");
    let chosen = Appearance {
        dark: true,
        variant: ColorVariant::Vibrant,
        reduce_motion: true,
    };
    AppearanceStore::at(Some(fixture.path()))
        .save(chosen)
        .unwrap();
    let text = fs::read_to_string(fixture.path()).unwrap();
    assert!(
        text.contains("# My desktop")
            && text.contains("96 # roomy dock")
            && text.contains("# keep this comment")
    );
    let d = fixture.read();
    assert_eq!(d.dock.height, 96.0);
    assert_eq!(d.colors.dark["primary"], "#123456");
    assert_eq!(d.appearance.theme, "dark");
    assert_eq!(d.appearance.variant, "Vibrant");
    assert!(d.appearance.reduce_motion);
}

#[test]
fn missing_document_migrates_legacy_choices_and_existing_document_takes_priority() {
    let fixture = Fixture::new();
    let legacy = fixture.path().with_file_name("appearance");
    let text = "# Old settings\ntheme=dark\nvariant=Vibrant\n";
    fs::write(&legacy, text).unwrap();
    let d = fixture.read();
    assert_eq!(d.appearance.theme, "dark");
    assert_eq!(d.appearance.variant, "Vibrant");
    assert_eq!(fs::read_to_string(&legacy).unwrap(), text);
    fixture.write("[appearance]\ntheme = 'light'\nvariant = 'Neutral'\n");
    let d = fixture.read();
    assert_eq!(d.appearance.theme, "light");
    assert_eq!(d.appearance.variant, "Neutral");
    assert_eq!(fs::read_to_string(legacy).unwrap(), text);
}

#[test]
fn configured_session_shares_geometry_pixels_and_preferences() {
    // Immutable process configuration is tested in a separate process so other
    // parallel tests keep deterministic defaults and never read the user's HOME.
    if std::env::var_os("MATERIALAND_CONFIG_TEST_CHILD").is_none() {
        let fixture = Fixture::new();
        fixture.write(CUSTOM);
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "config::design::tests::configured_session_shares_geometry_pixels_and_preferences",
                "--nocapture",
            ])
            .env("MATERIALAND_CONFIG_TEST_CHILD", "1")
            .env("XDG_CONFIG_HOME", &fixture.0)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    configured_session();
}

const CUSTOM: &str = r##"
# Custom dimensions must affect both drawing and input.
[navigation]
mode = "desktop"
[appearance]
theme = "dark"
variant = "Vibrant"
reduce_motion = true
seed = "#ab85df"
[topbar]
background_alpha = 1
height = 64
margin = 20
[dock]
height = 96
icon_size = 64
gap = 16
[window]
titlebar_height = 56
[launcher]
tile_size = 128
[home]
cell_height = 140
tile_height = 120
[apps]
medallion_radius = 40
icon_center_y = 42
label_y = 92
[typography.body_medium]
size = 18
line_height = 24
[colors.dark]
primary = "#123456"
surface_container_low = "#102030"
"##;

fn configured_session() {
    use crate::{
        desktop::State,
        graphics::text::Fonts,
        shell::{self, TopAction},
        theme::ThemeSpec,
    };
    use smithay::{reexports::wayland_server::Display, utils::Rectangle};
    initialize_design();
    let spec = ThemeSpec::from_config().0;
    let mut display = Display::new().unwrap();
    let mut state = State::new(&mut display, Fonts::load().unwrap(), vec![], vec![], spec);
    state.load_appearance();
    assert!(state.theme.is_dark && state.shell.reduce_motion);
    assert_eq!(
        state.theme.primary,
        crate::theme::parse_role_color("#123456").unwrap()
    );
    assert_eq!(state.available_area().loc.y, 104);
    let bar = shell::topbar_rect(1280.0);
    assert_eq!((bar.x, bar.y, bar.w, bar.h), (20.0, 20.0, 1240.0, 64.0));
    for action in [
        TopAction::Home,
        TopAction::Clock,
        TopAction::Theme,
        TopAction::Brightness,
        TopAction::QuickSettings,
        TopAction::Power,
    ] {
        let r = shell::topbar_button_rect(1280.0, action);
        assert_eq!(
            shell::topbar_hit(
                1280.0,
                (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into()
            ),
            Some(action)
        );
    }
    let theme = state.theme;
    let (mut buffer, _) = state
        .shell
        .render_topbar(&theme, &mut state.fonts, 1280.0, "", None);
    buffer
        .render()
        .draw::<_, ()>(|pixels| {
            assert_eq!(pixels.len(), 1240 * 64 * 4);
            let offset = (32 * 1240 + 620) * 4;
            assert_eq!(&pixels[offset..offset + 4], &[16, 32, 48, 255]);
            Ok(vec![])
        })
        .unwrap();
    for i in 0..4 {
        let r = shell::dock_item_rect(1280.0, 800.0, 4, i);
        assert_eq!(r.w, 64.0);
        assert_eq!(
            shell::dock_hit(
                1280.0,
                800.0,
                4,
                (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into()
            ),
            Some(i)
        );
    }
    let tile = shell::RectF {
        x: 100.0,
        y: 200.0,
        w: 128.0,
        h: 128.0,
    };
    let icon = shell::app_icon_rect(tile);
    assert_eq!((icon.x, icon.y, icon.w, icon.h), (124.0, 202.0, 80.0, 80.0));
    let frame = shell::decor_layout(Rectangle::new((100, 100).into(), (900, 540).into()));
    assert_eq!(frame.titlebar.h, 56.0);
    assert_eq!(
        shell::decor_hit(
            &frame,
            (f64::from(frame.close.0), f64::from(frame.close.1)).into()
        ),
        shell::DecorHit::Close
    );
    state.toggle_theme((500.0, 16.0).into());
    state.set_variant(ColorVariant::Neutral);
    state.toggle_reduce_motion();
    state.flush_appearance();
    let path = super::appearance_path().unwrap();
    let reloaded = parse_document(&load_document(&path, defaults()).unwrap()).unwrap();
    assert_eq!(reloaded.appearance.theme, "light");
    assert_eq!(reloaded.appearance.variant, "Neutral");
    assert!(!reloaded.appearance.reduce_motion);
    assert_eq!(reloaded.topbar.height, 64.0);
    assert_eq!(reloaded.typography.body_medium.size, 18.0);
    assert!(fs::read_to_string(path)
        .unwrap()
        .contains("# Custom dimensions"));
}

#[test]
fn tablet_profile_updates_legacy_geometry_without_changing_preferences_or_custom_mode() {
    let fixture = Fixture::new();
    let mut doc = defaults();
    doc["motion"].as_table_mut().unwrap().remove("preset");
    doc["navigation"]["mode"] = toml_edit::value("tablet");
    document::merge(
        doc.as_table_mut(),
        include_str!("../../../config/legacy-tablet.toml")
            .parse::<DocumentMut>()
            .unwrap()
            .as_table(),
    );
    doc["appearance"]["theme"] = toml_edit::value("dark");
    doc["appearance"]["reduce_motion"] = toml_edit::value(true);
    doc["apps"]["themed_icons"] = toml_edit::value(false);
    doc["overview"]["transition_stiffness"] = toml_edit::value(245.);
    fixture.write(&doc.to_string());
    let design = fixture.read();
    doc["navigation"]["visual_profile"] = toml_edit::value("custom");
    fixture.write(&doc.to_string());
    doc["motion"]["preset"] = toml_edit::value("expressive");
    assert_eq!(fixture.read(), parse_document(&doc).unwrap());
    assert_eq!(design.home.max_width, 1728.0);
    assert_eq!(design.dock.icon_size, 72.0);
    assert_eq!(design.appearance.theme, "dark");
    assert!(design.appearance.reduce_motion);
    assert!(!design.apps.themed_icons);
    assert_eq!(design.overview.transition_stiffness, 245.0);
}

#[test]
fn migration_keeps_an_exact_backup_and_runs_only_once() {
    let fixture = Fixture::new();
    let old = "# personal preferences\nschema_version = 1\n[navigation]\nmode = 'tablet'\n[dock]\ngap = 14\n";
    fixture.write(old);
    let first = load_or_create(&fixture.path()).unwrap();
    assert_eq!(first.navigation.mode, "android");
    assert_eq!(first.dock.gap, 14.0);
    let backup = fixture.path().with_file_name("config.toml.pre-android");
    assert_eq!(fs::read_to_string(&backup).unwrap(), old);
    let next = "schema_version = 2\n[navigation]\nmode = 'tablet'\n";
    fixture.write(next);
    assert_eq!(
        load_or_create(&fixture.path()).unwrap().navigation.mode,
        "tablet"
    );
    assert_eq!(fs::read_to_string(backup).unwrap(), old);
    assert_eq!(fs::read_to_string(fixture.path()).unwrap(), next);
}

#[test]
fn legacy_palette_settings_survive_load_and_save_with_new_names() {
    let fixture = Fixture::new();
    fixture.write(
        r#"schema_version = 2
[appearance]
palette_source = "dms"  # dms or local
dms_mode = "dark" # prefer dark
[home]
show_date = false # keep this
"#,
    );
    let design = fixture.read();
    assert_eq!(design.appearance.palette_source, "system");
    assert_eq!(design.appearance.color_mode, "dark");
    write_preferences(
        &fixture.path(),
        Appearance {
            dark: false,
            variant: ColorVariant::TonalSpot,
            reduce_motion: false,
        },
    )
    .unwrap();
    let saved = fs::read_to_string(fixture.path()).unwrap();
    assert!(!saved.contains("dms"));
    assert!(saved.contains("# system or local"));
    assert!(saved.contains("color_mode") && saved.contains("# prefer dark"));
    assert!(saved.contains("show_date = false # keep this"));
    assert_eq!(fixture.read().appearance.color_mode, "dark");
    fixture.write(
        r#"[appearance]
color_mode = "light"
dms_mode = "dark"
"#,
    );
    assert_eq!(fixture.read().appearance.color_mode, "light");
}

#[test]
fn smart_dock_tiles_are_an_ordered_nonempty_subset() {
    let mut doc = defaults();
    for invalid in [
        r#"[]"#,
        r#"["wifi", "wifi"]"#,
        r#"["other"]"#,
        r#"["reduce_motion"]"#,
    ] {
        doc["smart_dock"]["tiles"] = toml_edit::Item::Value(invalid.parse().unwrap());
        assert!(parse_document(&doc).is_err(), "{invalid}");
    }
    doc["smart_dock"]["tiles"] = toml_edit::Item::Value(r#"["wifi", "sound"]"#.parse().unwrap());
    assert_eq!(
        parse_document(&doc).unwrap().smart_dock.tiles,
        [QuickAction::Wifi, QuickAction::Sound]
    );
}

#[test]
fn android_is_default_and_only_upgrades_the_generated_smart_dock_layout() {
    let fixture = Fixture::new();
    let defaults = load_or_create(&fixture.path()).unwrap();
    assert_eq!(defaults.navigation.mode, "android");
    assert_eq!(defaults.schema_version, 3);

    assert!(defaults.launcher.fullscreen && defaults.shade.fullscreen);
    assert!(defaults.dock.margin >= 48.);
    let previous = "schema_version = 2\n[navigation]\nmode = 'smart_dock' # old layout\nvisual_profile = 'pixel_tablet_2025'\n[appearance]\nreduce_motion = true\n";
    fixture.write(previous);
    let next = load_or_create(&fixture.path()).unwrap();
    assert_eq!(next.navigation.mode, "android");
    assert!(next.appearance.reduce_motion);
    assert_eq!(
        fs::read_to_string(fixture.path().with_file_name("config.toml.pre-android")).unwrap(),
        previous
    );
    let saved = fs::read_to_string(fixture.path()).unwrap();
    assert!(saved.contains("# old layout"));
    assert_eq!(load_or_create(&fixture.path()).unwrap(), next);
    for legacy in [
        "schema_version = 2\n[navigation]\nmode = 'smart_dock'\n".to_string(),
        previous.replace("pixel_tablet_2025", "custom"),
        previous.replace("schema_version = 2", "schema_version = 3"),
    ] {
        fixture.write(&legacy);
        assert_eq!(
            load_or_create(&fixture.path()).unwrap().navigation.mode,
            "smart_dock"
        );
        assert_eq!(fs::read_to_string(fixture.path()).unwrap(), legacy);
    }
    for key in ["navigation", "wallpaper", "clock", "language"] {
        let mut bad = super::document::startup_defaults();
        bad["android"][key] = toml_edit::value("invalid");
        assert!(parse_document(&bad).is_err());
    }
}

#[test]
fn android_overrides_reset_and_compaction_share_the_live_profile() {
    let f = Fixture::new();
    f.write("schema_version=3\n[android]\nnavigation='gestures'\n[home]\nmax_width=1728 # keep\n[dock]\nicon_size=56\n[statusbar]\nheight=44\n[launcher]\ntile_size=140\n");
    let (shown, before) = settings::edit(&f.path(), None, None).unwrap();
    assert_eq!(before, f.read());
    assert_eq!(before.dock.margin, 34.);
    assert_eq!(before.home.max_width, 1728.);
    assert_eq!(before.dock.icon_size, 56.);
    assert_eq!(before.launcher.tile_size, 140.);
    assert_eq!(before.statusbar.height, 44.);
    let legacy = profiles::fixture("[home]\ntile_height=145");
    assert_eq!(legacy.home.cell_height, 136.);
    assert_eq!(
        shown.parse::<DocumentMut>().unwrap()["dock"]["margin"].as_float(),
        Some(34.)
    );
    let compact =
        compact::compact_document(&fs::read_to_string(f.path()).unwrap().parse().unwrap());
    f.write(&compact.to_string());
    assert_eq!(before, f.read());
    let saved = fs::read_to_string(f.path()).unwrap();
    assert!(settings::edit(&f.path(), Some("dock.icon_size"), Some("96")).is_err());
    assert_eq!(saved, fs::read_to_string(f.path()).unwrap());
    let next = settings::edit(&f.path(), Some("dock.icon_size"), None)
        .unwrap()
        .1;
    assert_eq!(next.dock.icon_size, 60.);
    assert_eq!(next.home.max_width, 1728.);
    assert_eq!(next, f.read());
    assert_eq!(
        settings::edit(&f.path(), Some("android.navigation"), Some("'buttons'"))
            .unwrap()
            .1
            .dock
            .margin,
        60.
    );
}

#[test]
fn generated_android_file_migrates_once_without_losing_customizations() {
    let f = Fixture::new();
    let mut generated = defaults();
    generated["motion"].as_table_mut().unwrap().remove("preset");
    for template in [
        include_str!("../../../config/legacy-tablet.toml"),
        include_str!("../../../config/legacy-motion.toml"),
    ] {
        document::merge(
            generated.as_table_mut(),
            template.parse::<DocumentMut>().unwrap().as_table(),
        );
    }
    generated["motion"]["window_damping"] = toml_edit::value(0.9);
    generated["dock"]["gap"] = toml_edit::value(17);
    generated["android"]["navigation"] = toml_edit::value("gestures");
    generated["calendar"]["grid_padding"] = toml_edit::value(10);
    generated["input"]["touchpad"]["invert_scroll"] = toml_edit::value(true);
    let text = generated.to_string();
    f.write(&text);
    let checked = f.read();
    assert_eq!(text, fs::read_to_string(f.path()).unwrap());
    let d = load_or_create(&f.path()).unwrap();
    assert_eq!(d, checked);
    assert_eq!(
        (d.home.max_width, d.dock.gap, d.dock.margin),
        (1584., 17., 34.)
    );
    assert_eq!(d.calendar.grid_padding, 10.);
    assert_eq!(d.motion.window_damping, 0.9);
    assert_eq!(d.motion.window_stiffness, 350.);
    assert!(d.input.touchpad.invert_scroll);
    assert_eq!(
        fs::read_to_string(f.path().with_file_name("config.toml.pre-profile")).unwrap(),
        text
    );
    let migrated = fs::read_to_string(f.path()).unwrap();
    assert_eq!(d, load_or_create(&f.path()).unwrap());
    assert_eq!(migrated, fs::read_to_string(f.path()).unwrap());
}

#[test]
fn presets_preserve_explicit_coefficients_and_apply_speed_once() {
    let android = profiles::fixture("[navigation]\nmode='android'");
    let m = android.motion;
    assert_eq!((m.spatial_stiffness, m.spatial_damping), (380., 0.8));
    assert_eq!((m.responsive_stiffness, m.responsive_damping), (800., 0.6));
    assert_eq!((m.effects_stiffness, m.effects_damping), (1600., 1.));
    for name in ["expressive", "standard", "smooth", "responsive", "legacy"] {
        let d=profiles::fixture(&format!("[motion]\npreset='{name}'\nspeed=1.5\nlarge_speed=2\nwindow_stiffness=300\nwindow_damping=0.9\n"));
        assert_eq!(d.motion.window_stiffness, 2700.);
        assert_eq!(d.motion.window_damping, 0.9);
        assert!(d.motion.effects_damping >= 1. && d.overview.dismiss_damping >= 1.);
    }
    assert_eq!(
        profiles::fixture("[motion]\npreset='legacy'")
            .motion
            .spatial_stiffness,
        420.
    );
    let calm = profiles::fixture("[motion]\nbounce=0");
    assert_eq!(calm.motion.responsive_damping, 1.);
    assert_eq!(calm.overview.transition_damping, 1.);
    for invalid in [
        "preset='other'",
        "speed=nan",
        "effects_speed=3",
        "large_speed=0",
        "bounce=2",
    ] {
        let f = Fixture::new();
        f.write(&format!("[motion]\n{invalid}"));
        assert!(load_or_create(&f.path()).is_err());
    }
}

#[test]
fn android_tile_editor_validates_persists_and_resets_independently() {
    let fixture = Fixture::new();
    fixture.write("schema_version = 3\n[smart_dock]\ntiles=['sound'] # independent\n");
    let path = fixture.path();
    let update = |key, value| settings::edit(&path, Some(key), value);
    let before = fs::read_to_string(&path).unwrap();
    for (key, bad) in [
        ("android.tiles", "[]"),
        ("android.tiles", "['wifi','wifi']"),
        ("android.tiles", "['brightness']"),
        ("android.tiles", "['settings']"),
        ("android.compact_tiles", "['sound']"),
        ("android.compact_tiles", "['quiet','quiet']"),
        ("android.tile_columns", "0"),
        ("android.tile_columns", "4"),
    ] {
        assert!(update(key, Some(bad)).is_err(), "{bad}");
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }
    update("android.tiles", Some("['quiet','wifi']")).unwrap();
    update("android.compact_tiles", Some("[]")).unwrap();
    update("android.tile_columns", Some("3")).unwrap();
    let d = fixture.read();
    assert_eq!(d.android.tiles, [QuickAction::Quiet, QuickAction::Wifi]);
    assert!(d.android.compact_tiles.is_empty());
    assert_eq!(d.android.tile_columns, 3);
    for key in [
        "android.tiles",
        "android.tile_columns",
        "android.compact_tiles",
    ] {
        update(key, None).unwrap();
    }
    let d = fixture.read();
    assert_eq!(d.android, built_in_design().android);
    assert_eq!(d.smart_dock.tiles, [QuickAction::Sound]);
    assert!(fs::read_to_string(&path).unwrap().contains("# independent"));
}

#[test]
fn previewing_a_preset_never_changes_the_saved_overrides() {
    let f = Fixture::new();
    let text = "schema_version=3\n[motion]\nwindow_damping=0.88\n";
    f.write(text);
    let d = settings::preview_at(&f.path(), "smooth").unwrap();
    assert_eq!(d.motion.spatial_damping, 1.);
    assert_eq!(d.motion.window_damping, 0.88);
    assert!(settings::preview_at(&f.path(), "broken").is_err());
    assert_eq!(fs::read_to_string(f.path()).unwrap(), text);
    let reference = default_config_reference().parse::<DocumentMut>().unwrap();
    assert_eq!(
        parse_document(&reference).unwrap(),
        profiles::android_defaults()
    );
}

#[test]
fn image_wallpaper_and_palette_share_one_validated_asset() {
    let f = Fixture::new();
    let mut image = tiny_skia::Pixmap::new(8, 4).unwrap();
    image.fill(tiny_skia::Color::from_rgba8(240, 110, 40, 128));
    let file = f.0.join("personal.png");
    image.save_png(&file).unwrap();
    f.write("schema_version=3\n[appearance]\nseed=''\n");
    let path = f.path();
    let set = |key: &str, raw: &str| settings::edit(&path, Some(key), Some(raw));
    assert!(set("android.wallpaper", "'image'").is_err());
    let d = set("appearance.wallpaper", &format!("'{}'", file.display()))
        .unwrap()
        .1;
    let art = d.image.unwrap();
    assert_eq!((art.pixels.width(), art.pixels.height()), (8, 4));
    let p = art.pixels.pixel(0, 0).unwrap();
    assert_eq!((p.red(), p.alpha()), (120, 128));
    assert_eq!(art.seed >> 24, 255);
    assert!(set("android.wallpaper", "'image'").is_ok());
    let before = fs::read_to_string(&path).unwrap();
    for (key, bad) in [
        ("appearance.wallpaper", "'/dev/null'"),
        ("appearance.wallpaper", "'/missing/file.jpg'"),
        ("appearance.wallpaper_mode", "'stretch'"),
        ("appearance.wallpaper_x", "1.1"),
        ("apps.icon_shape", "'missing'"),
        ("home.clock_side", "'other'"),
        ("fonts.scale", "1.26"),
    ] {
        assert!(set(key, bad).is_err(), "{key}");
    }
    assert_eq!(before, fs::read_to_string(path).unwrap());
}

#[test]
fn explicit_layout_is_stable_across_version_migration_and_restarts() {
    let f = Fixture::new();
    let partial = "[navigation]\nmode='tablet'\n[dock]\ngap=18\n";
    f.write(partial);
    let design = load_or_create(&f.path()).unwrap();
    assert_eq!(design.navigation.mode, "tablet");
    assert_eq!(design.dock.gap, 18.);
    assert_eq!(fs::read_to_string(f.path()).unwrap(), partial);
    let prior =
        "schema_version=2\n[navigation]\nmode='tablet'\nvisual_profile='pixel_tablet_2025'\n";
    f.write(prior);
    let d = settings::edit(&f.path(), Some("navigation.mode"), Some("'smart_dock'"))
        .unwrap()
        .1;
    assert_eq!(d.navigation.mode, "smart_dock");
    assert_eq!(d, load_or_create(&f.path()).unwrap());
    assert_eq!(
        fs::read_to_string(f.path().with_file_name("config.toml.pre-android")).unwrap(),
        prior
    );
    for version in ["0", "-1", "'3'", "999"] {
        let saved = format!("schema_version={version}\n[navigation]\nmode='tablet'");
        f.write(&saved);
        assert!(load_or_create(&f.path()).is_err());
        assert_eq!(fs::read_to_string(f.path()).unwrap(), saved);
    }
}

#[test]
fn failed_font_preparation_preserves_the_original_settings_file() {
    let f = Fixture::new();
    let original = "# Keep my comment\n[fonts]\nfamily = 'roboto'\n";
    f.write(original);
    fs::write(f.0.join("Regular.ttf"), b"broken").unwrap();
    let path = format!("'{}'", f.0.display());
    let result = settings::edit_with(&f.path(), Some("fonts.directory"), Some(&path), |d| {
        crate::graphics::text::Fonts::for_design(d).map(drop)
    });
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(fs::read_to_string(f.path()).unwrap(), original);
}
