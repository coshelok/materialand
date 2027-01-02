//! Private per-session request socket. File I/O stays on the listener thread.
use crate::{config, desktop::State, Result};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixListener,
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};

/// Only these built-in settings destinations can be requested by launcher results.
pub const TARGETS: &[(&str, &str, &str)] = &[
    (
        "appearance",
        "Appearance",
        "theme palette wallpaper colors тема обои цвета внешний вид",
    ),
    ("taskbar", "Taskbar", "dock tray pins док панель задач"),
    (
        "desktop",
        "Desktop & apps",
        "launcher icons shortcuts рабочий стол приложения",
    ),
    ("windows", "Windows", "split overview recent windows окна"),
    (
        "input",
        "Keyboard & pointer",
        "mouse touchpad keyboard keys shortcuts клавиатура мышь тачпад",
    ),
    ("motion", "Motion", "animation spring анимации"),
    (
        "notifications",
        "Notifications & controls",
        "shade tiles alerts quick settings шторка уведомления плитки",
    ),
    (
        "displays",
        "Displays",
        "screen monitor resolution refresh brightness экран экраны яркость монитор",
    ),
    (
        "sound",
        "Sound",
        "audio output volume microphone speakers звук громкость аудио",
    ),
    ("network", "Network", "wifi wi-fi internet сеть интернет"),
    ("bluetooth", "Bluetooth", "paired devices блютуз"),
    ("power", "Power", "energy battery profiles питание батарея"),
    ("advanced", "Advanced", "shape shadow radius"),
    (
        "reduce-motion",
        "Reduce motion",
        "reduced motion убрать анимации уменьшить движение",
    ),
    ("clock", "Show clock", "clock часы"),
    ("date", "Show date", "дата"),
    ("layout", "Desktop layout", "tablet режим планшет"),
    (
        "tiles",
        "Quick settings tiles",
        "tiles order порядок плиток",
    ),
    (
        "tray",
        "System tray order",
        "tray icons трей порядок значков",
    ),
    ("palette", "Color source", "system palette палитра"),
    (
        "color-mode",
        "Color mode",
        "light dark theme светлая темная тёмная тема",
    ),
    ("seed", "Local seed color", "цвет акцент"),
    ("variant", "Local palette variant", "вариант палитры"),
    ("history", "History limit", "история уведомлений"),
];

/// Category colors shared by launcher results and the Settings sidebar.
pub(crate) fn badge(id: &str) -> (u32, u32) {
    match id {
        "appearance" | "palette" | "color-mode" | "seed" | "variant" | "sound" => {
            (0xffdae4, 0x842143)
        }
        "desktop" | "motion" | "reduce-motion" | "power" => (0xb6f2d3, 0x005136),
        "displays" | "notifications" | "tiles" | "history" => (0xffe3b4, 0x6a4100),
        "advanced" | "windows" | "bluetooth" => (0xe6deff, 0x49359b),
        _ => (0xd3e4ff, 0x074585),
    }
}

pub fn open_target(state: &State, id: &str) -> Option<u64> {
    open_with(state, format!("--settings={id}"))
}
pub fn open(state: &State) {
    open_with(state, "--settings".into());
}
fn open_with(state: &State, option: String) -> Option<u64> {
    match std::env::current_exe() {
        Ok(exe) => state
            .launches
            .spawn_program(&[exe.to_string_lossy().into_owned(), option], "Settings"),
        Err(error) => {
            state.launches.failed("Settings", error);
            None
        }
    }
}
/// Run in the short-lived --settings process, never on the compositor
/// thread. Deliver the page before the restored task has finished opening.
/// A missing owner, an older client or an unavailable bus falls through
/// to the normal GApplication command-line path.
fn activate_existing(page: &str) -> bool {
    use zbus::{proxy::MethodFlags, zvariant::Value};
    if std::env::var_os("MATERIALAND_SETTINGS_SOCKET").is_none() {
        return false;
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    let activate = async {
        let connection = zbus::Connection::session().await?;
        let app = zbus::Proxy::new(
            &connection,
            "org.materialand.Settings",
            "/org/materialand/Settings",
            "org.freedesktop.Application",
        )
        .await?;
        let params = vec![Value::from(page)];
        let context = std::collections::HashMap::<&str, Value>::new();
        app.call_with_flags::<_, _, ()>(
            "ActivateAction",
            MethodFlags::NoAutoStart.into(),
            &("open-page", params, context),
        )
        .await
    };
    runtime.block_on(async {
        matches!(
            tokio::time::timeout(Duration::from_millis(250), activate).await,
            Ok(Ok(Some(())))
        )
    })
}

pub fn launch(page: &str) -> Result<()> {
    use std::os::unix::process::CommandExt;
    if activate_existing(page) {
        return Ok(());
    }
    let mut cmd = std::process::Command::new("python3");
    cmd.args([
        "-c",
        concat!(
            include_str!("settings_ui.py"),
            "\n",
            include_str!("settings.py")
        ),
        page,
    ])
    .env("GDK_BACKEND", "wayland");
    // Keep the small settings client on the same graphics API as the
    // compositor. Avoid a second Vulkan device and its cold pipeline setup.
    // Honor an explicit renderer, including the software fallback.
    if std::env::var_os("GSK_RENDERER").is_none() {
        cmd.env("GSK_RENDERER", "gl");
    }
    // Process-local Pango registration keeps the UI in sync without
    // installing fonts or changing the user's fontconfig configuration.
    if let Some(dir) = crate::graphics::text::font_search_roots("")
        .into_iter()
        .find(|dir| dir.join("GoogleSans-Regular.ttf").is_file())
    {
        cmd.env("MATERIALAND_UI_FONTS", dir);
    }
    Err(cmd.exec().into())
}
pub struct Request {
    pub args: Value,
    pub design: Option<config::Design>,
    fonts: Option<crate::graphics::text::Fonts>,
    pub reply: mpsc::Sender<std::result::Result<Value, String>>,
}
pub struct Server {
    requests: mpsc::Receiver<Request>,
    path: PathBuf,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
impl Server {
    pub fn start(wake: super::Wake) -> Result<Self> {
        let path =
            PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime directory")?)
                .join(format!("{}.settings", std::env::var("WAYLAND_DISPLAY")?));
        let listener = UnixListener::bind(&path)?;
        std::env::set_var("MATERIALAND_SETTINGS_SOCKET", &path);
        let (tx, requests) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let timeout = Some(Duration::from_secs(5));
                let _ = stream.set_read_timeout(timeout);
                let _ = stream.set_write_timeout(timeout);
                let result = (|| -> Result<Value> {
                    let mut line = String::new();
                    BufReader::new((&stream).take(65536)).read_line(&mut line)?;
                    let args: Value = serde_json::from_str(&line)?;
                    let op = args["op"].as_str().ok_or("missing operation")?;
                    let mut design = None;
                    if op == "motion-preview" {
                        let preset = args["preset"].as_str().ok_or("missing motion preset")?;
                        return Ok(json!(motion_samples(&config::preview_motion(preset)?)));
                    }
                    if op == "get" {
                        return Ok(json!(config::settings_document(None, None, |_| Ok(()))?.0));
                    }
                    let mut fonts = None;
                    if op == "set" || op == "reset" {
                        let key = args["key"].as_str().ok_or("missing key")?;
                        let value = if op == "set" {
                            Some(args["value"].as_str().ok_or("missing TOML value")?)
                        } else {
                            None
                        };
                        let old = config::design();
                        // Prepare complete faces here before writing and before
                        // waking the compositor. Keep slider changes inexpensive.
                        let (_, next) = config::settings_document(Some(key), value, |d| {
                            if d.fonts.directory != old.fonts.directory
                                || d.fonts.family != old.fonts.family
                                || d.fonts.symbols != old.fonts.symbols
                                || d.navigation.mode != old.navigation.mode
                            {
                                fonts = Some(crate::graphics::text::Fonts::for_design(d)?);
                            }
                            Ok(())
                        })?;
                        design = Some(next);
                    }
                    let (reply, rx) = mpsc::channel();
                    tx.send(Request {
                        fonts,
                        args,
                        design,
                        reply,
                    })
                    .map_err(|_| "session ended")?;
                    wake.notify();
                    Ok(rx.recv_timeout(Duration::from_secs(4))??)
                })();
                let response = match result {
                    Ok(value) => json!({"result":value}),
                    Err(e) => json!({"error":e.to_string()}),
                };
                let _ = writeln!(stream, "{response}");
            }
        });
        Ok(Self { requests, path })
    }
    pub fn poll(
        &self,
        state: &mut State,
        mut display: impl FnMut(&Value, &mut State) -> std::result::Result<Value, String>,
    ) -> bool {
        let mut dirty = false;
        while let Ok(req) = self.requests.try_recv() {
            let result = if let Some(design) = req.design {
                let old_area = state.available_area();
                let old_design = config::design();
                let old_mode = &old_design.navigation.mode;
                let geometry = old_design.fonts != design.fonts
                    || old_design.navigation != design.navigation
                    || old_design.android != design.android
                    || old_design.statusbar != design.statusbar
                    || old_design.dock != design.dock
                    || old_design.home != design.home
                    || old_design.launcher != design.launcher
                    || old_design.apps != design.apps
                    || old_design.shade != design.shade
                    || old_design.smart_dock != design.smart_dock
                    || old_design.quick_settings != design.quick_settings
                    || old_design.overview != design.overview;
                if geometry {
                    crate::input::cancel_shell_geometry(state);
                }
                let motion_changed =
                    old_design.motion != design.motion || old_design.overview != design.overview;
                if let Some(fonts) = req.fonts {
                    state.fonts = fonts;
                }
                config::install_design(design);
                if motion_changed {
                    state.shell.retune_motion();
                    state.overview.retune_motion();
                }
                state.theme_spec = crate::theme::ThemeSpec::from_config().0;
                state.shell.spec = state.theme_spec;
                let prefs = &config::design().appearance;
                state.theme = if prefs.theme == "dark" {
                    state.theme_spec.dark()
                } else {
                    state.theme_spec.light()
                };
                state.shell.set_reduce_motion(prefs.reduce_motion);
                if old_mode != &config::design().navigation.mode
                    || old_design.android.language != config::design().android.language
                {
                    let apps = crate::shell::Shell::session_apps(state.shell.apps.clone());
                    state
                        .shell
                        .replace_apps(apps, state.shell.terminal_app.clone());
                    state.shortcut_drag = None;
                }
                if old_mode != &config::design().navigation.mode
                    || old_area != state.available_area()
                    || old_design.window.titlebar_height != config::design().window.titlebar_height
                    || old_design.window.border != config::design().window.border
                {
                    state.reflow_work_area();
                }
                if geometry {
                    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
                    state.shell.clamp_home_page(w, h);
                    state.shell.clamp_launcher_scroll(w, h);
                    state.shell.clamp_shade_scroll(w, h);
                }
                let current = config::design();
                let was = &old_design.appearance;
                if old_mode != &current.navigation.mode
                    || old_design.android.wallpaper != current.android.wallpaper
                    || old_design.wallpaper != current.wallpaper
                    || was.wallpaper != prefs.wallpaper
                    || was.wallpaper_mode != prefs.wallpaper_mode
                    || was.wallpaper_x != prefs.wallpaper_x
                    || was.wallpaper_y != prefs.wallpaper_y
                    || req.args["key"] == "appearance.wallpaper"
                {
                    state.shell.invalidate_wallpaper();
                }
                Ok(json!(true))
            } else if req.args["op"] == "palette" {
                let hex = |color: tiny_skia::Color| {
                    format!(
                        "#{:02x}{:02x}{:02x}",
                        (color.red() * 255.0).round() as u8,
                        (color.green() * 255.0).round() as u8,
                        (color.blue() * 255.0).round() as u8
                    )
                };
                let t = state.theme;
                let design = config::design();
                let badges = TARGETS
                    .iter()
                    .map(|(id, page, _)| (*page, badge(id)))
                    .collect::<std::collections::BTreeMap<_, _>>();
                Ok(json!({
                    "badges": badges,
                    // The shade and Style can change these while Settings
                    // is still mapped. Read the live selection even if its
                    // asynchronous write has not reached disk yet.
                    "live": {
                        "appearance.theme": if state.shell.using_system_palette {
                            design.appearance.theme.as_str()
                        } else if t.is_dark { "dark" } else { "light" },
                        "appearance.color_mode": design.appearance.color_mode,
                        "appearance.palette_source": design.appearance.palette_source,
                        "appearance.variant": state.theme_spec.variant.name(),
                        "appearance.reduce_motion": state.shell.reduce_motion,
                        "android.wallpaper": design.android.wallpaper,
                        "android.clock": design.android.clock,
                        "android.show_timer": design.android.show_timer,
                        "android.show_player": design.android.show_player,
                        "android.tiles": design.android.tiles,
                        "android.compact_tiles": design.android.compact_tiles,
                    },
                    "dark": t.is_dark, "ru": crate::shell::russian(),
                    "scale": design.fonts.scale,
                    "motion": !state.shell.reduce_motion,
                    "google_sans": design.fonts.family == "google_sans" ||
                        design.fonts.family == "auto" && crate::shell::android_mode(),
                    "accent": hex(t.primary), "on_accent": hex(t.on_primary),
                    "background": hex(t.surface), "sidebar": hex(t.surface_container_low),
                    "card": hex(if t.is_dark {t.surface_container} else {t.surface_container_lowest}),
                    "on_surface": hex(t.on_surface), "detail": hex(t.on_surface_variant),
                    "outline": hex(t.outline_variant), "high": hex(t.surface_container_highest),
                    "selected": hex(t.secondary_container), "on_selected": hex(t.on_secondary_container),
                    "accent_bg": hex(t.primary_container), "on_accent_bg": hex(t.on_primary_container),
                    "tertiary": hex(t.tertiary_container), "on_tertiary": hex(t.on_tertiary_container),
                }))
            } else if req.args["op"] == "apps" {
                let icons = req.args["icons"] == true;
                Ok(json!(state
                    .shell
                    .pin_choices()
                    .map(|(app, pinned)| if icons {
                        json!([app.identity(), app.name, pinned, app.icon])
                    } else {
                        json!([app.identity(), app.name, pinned])
                    })
                    .collect::<Vec<_>>()))
            } else if req.args["op"] == "pin" {
                if let Some(app) = state
                    .shell
                    .apps
                    .iter()
                    .find(|a| Some(a.identity().as_str()) == req.args["app"].as_str())
                    .cloned()
                {
                    if let Some(want) = req.args["pinned"].as_bool() {
                        if state.shell.is_pinned(&app) == want {
                            Ok(json!(want))
                        } else {
                            state
                                .shell
                                .toggle_pin(app)
                                .map(|()| json!(want))
                                .map_err(|e| e.to_string())
                        }
                    } else {
                        Err("expected a pin state".into())
                    }
                } else {
                    Err("unknown application".into())
                }
            } else if req.args["op"] == "brightness" {
                if !state.shell.brightness_available {
                    Err("Brightness is controlled by the host or unavailable".into())
                } else if let Some(v) = req.args["value"]
                    .as_f64()
                    .filter(|v| (0.0..=1.0).contains(v))
                {
                    state.brightness = (v as f32).max(crate::shell::BRIGHTNESS_MIN);
                    Ok(json!(state.brightness))
                } else {
                    Ok(json!(state.brightness))
                }
            } else {
                display(&req.args, state)
            };
            dirty |= !matches!(
                req.args["op"].as_str(),
                Some("palette" | "apps" | "display")
            );
            let _ = req.reply.send(result);
        }
        dirty
    }
}

/// One second of press, shade and effect samples. The GTK client indexes them
/// from its own frame clock. No callbacks are needed from the compositor loop.
fn motion_samples(design: &config::Design) -> Vec<[f32; 3]> {
    use crate::motion::Spring;
    if design.appearance.reduce_motion {
        return vec![];
    }
    let m = &design.motion;
    let (k, z) = if matches!(design.navigation.mode.as_str(), "android" | "tablet") {
        (m.sheet_stiffness, m.sheet_damping)
    } else {
        (m.spatial_stiffness, m.spatial_damping)
    };
    let mut press = Spring::at(0., m.responsive_stiffness, m.responsive_damping);
    let mut panel = Spring::at(0., k, z);
    let mut effect = Spring::at(0., m.effects_stiffness, m.effects_damping);
    (0..=240)
        .map(|frame| {
            if matches!(frame, 0 | 120) {
                let open = frame == 0;
                let target = if open { 1. } else { 0. };
                press.set_target(target);
                panel.set_panel_target(open, k * m.shade_speed.powi(2), z);
                effect.set_target(target);
            }
            let samples = [press.value(), panel.value(), effect.value()];
            for track in [&mut press, &mut panel, &mut effect] {
                track.step(1. / 240.);
            }
            samples
        })
        .collect()
}

#[test]
fn preview_uses_resolved_springs_and_respects_accessibility() {
    let mut d = config::Design::android_fixture("buttons");
    let samples = motion_samples(&d);
    assert_eq!(samples[0], [0.; 3]);
    assert!(samples[12][0] > samples[12][1]);
    assert!(samples[0..120]
        .iter()
        .all(|track| (0.0..=1.0).contains(&track[2])));
    assert!(samples[240].iter().all(|v| v.abs() < 0.01));
    d.appearance.reduce_motion = true;
    assert!(motion_samples(&d).is_empty());
}
