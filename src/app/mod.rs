//! Application bootstrap; display backends own their event loops and devices.
mod cli;
pub mod clients;
pub mod clock;
pub mod runtime;
pub mod session_bus;
pub(crate) mod settings;
mod tick;
use crate::{backend, config, desktop::State, graphics::text::Fonts, theme::ThemeSpec, Result};
use smithay::{backend::allocator::Format, reexports::wayland_server::Display};
pub use tick::{frame_interval, Ticker};
#[derive(Clone, Default)]
pub struct Wake(pub Option<calloop::LoopSignal>);
impl Wake {
    pub fn notify(&self) {
        if let Some(signal) = &self.0 {
            signal.wakeup();
        }
    }
}
pub fn create(formats: Vec<Format>, wake: Wake) -> Result<(Display<State>, State)> {
    let mut display = Display::new()?;
    let (spec, source) = ThemeSpec::from_config();
    tracing::info!(source=%source.describe(),"material palette");
    let mut state = State::new(
        &mut display,
        Fonts::load()?,
        config::scan_apps(),
        formats,
        spec,
    );
    state.services = crate::system::Services::start(wake);
    state.load_appearance();
    state.shell.load_pins();
    state.shell.load_home();
    Ok((display, state))
}
pub fn run() -> Result<()> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "materialand=info".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();
    let mode = cli::parse(
        std::env::args().skip(1),
        std::env::var("MATERIALAND_NESTED").is_ok_and(|v| v == "1"),
    )?;
    if let cli::Mode::Settings(page) = mode {
        return settings::launch(page);
    }
    if mode == cli::Mode::Help {
        cli::help();
        return Ok(());
    }
    if mode == cli::Mode::PrintConfig {
        print!("{}", config::DEFAULT_CONFIG);
        return Ok(());
    }
    if mode == cli::Mode::CheckConfig {
        config::check_design_file()?;
        return Ok(());
    }
    if mode == cli::Mode::InitConfig {
        config::initialize_design_file()?;
        return Ok(());
    }
    if mode == cli::Mode::CompactConfig {
        config::compact_config_file()?;
        return Ok(());
    }
    if matches!(mode, cli::Mode::Direct | cli::Mode::Nested) {
        config::initialize_design();
    }
    runtime::prepare()?;
    match mode {
        cli::Mode::Nested => backend::nested::run(),
        cli::Mode::Probe => backend::drm::probe(),
        cli::Mode::Direct => {
            let event_loop =
                smithay::reexports::calloop::EventLoop::<backend::drm::App>::try_new()?;
            let backend = backend::drm::Backend::new(event_loop.handle())?;
            let (display, mut state) = create(backend.dmabuf_formats(), Wake::default())?;
            state.session_mode = true;
            let listener = runtime::socket()?;
            let _bus = session_bus::SessionBus::start();
            state.notifications = crate::notifications::Notifications::start(Wake::default());
            let ticker = Ticker::new(&mut state, Wake::default());
            backend::drm::run(event_loop, display, state, listener, ticker, backend)
        }
        cli::Mode::Settings(_)
        | cli::Mode::Help
        | cli::Mode::PrintConfig
        | cli::Mode::CheckConfig
        | cli::Mode::InitConfig
        | cli::Mode::CompactConfig => unreachable!(),
    }
}
