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
        "theme palette wallpaper colors тема обои цвета",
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
        "screen monitor resolution refresh brightness экран яркость монитор",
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
        "reduced motion убрать анимации",
    ),
    ("clock", "Show clock", "clock часы"),
    ("date", "Show date", "дата"),
    ("layout", "Desktop layout", "tablet режим планшет"),
    (
        "tiles",
        "Quick settings tiles",
        "tiles order порядок плиток",
    ),
    ("tray", "System tray order", "tray icons трей"),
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

pub fn open_target(state: &State, id: &str) {
    open_with(state, format!("--settings={id}"));
}
pub fn open(state: &State, sound: bool) {
    open_with(
        state,
        if sound {
            "--sound-settings"
        } else {
            "--settings"
        }
        .into(),
    );
}
fn open_with(state: &State, option: String) {
    match std::env::current_exe() {
        Ok(exe) => {
            state
                .launches
                .spawn_program(&[exe.to_string_lossy().into_owned(), option], "Settings");
        }
        Err(error) => state.launches.failed("Settings", error),
    }
}
pub fn launch(page: &str) -> Result<()> {
    use std::os::unix::process::CommandExt;
    Err(std::process::Command::new("python3")
        .args(["-c", include_str!("settings.py"), page])
        .env("GDK_BACKEND", "wayland")
        .exec()
        .into())
}
pub struct Request {
    pub args: Value,
    pub design: Option<config::Design>,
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
                    if op == "get" {
                        return Ok(json!(config::settings_document(None, None)?.0));
                    }
                    if op == "set" || op == "reset" {
                        let key = args["key"].as_str().ok_or("missing key")?;
                        let value = if op == "set" {
                            Some(args["value"].as_str().ok_or("missing TOML value")?)
                        } else {
                            None
                        };
                        design = Some(config::settings_document(Some(key), value)?.1);
                    }
                    let (reply, rx) = mpsc::channel();
                    tx.send(Request {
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
                let old = crate::shell::bottom_inset();
                let old_design = config::design();
                let old_mode = &old_design.navigation.mode;
                config::install_design(design);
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
                    || old != crate::shell::bottom_inset()
                {
                    state.reflow_work_area();
                }
                state.shell.mark_dirty();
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
                Ok(
                    json!({"dark":t.is_dark,"accent":hex(t.primary),"on_accent":hex(t.on_primary),"background":hex(t.surface),"sidebar":hex(t.surface_container_low),"card":hex(t.surface_container),"on_surface":hex(t.on_surface),"outline":hex(t.outline_variant)}),
                )
            } else if req.args["op"] == "apps" {
                Ok(json!(state
                    .shell
                    .apps
                    .iter()
                    .map(|app| json!([app.identity(), app.name, state.shell.is_pinned(app)]))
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
