//! Development-only nested diagnostics. No client names, keycodes or cursor
//! coordinates in the trace. Pixel capture requires a separate explicit opt-in.
use crate::desktop::State;
use smithay::{
    backend::renderer::gles::{GlesRenderer, GlesTarget},
    utils::{Physical, Size},
};
use std::{
    fs::{DirBuilder, File},
    io::{self, BufWriter, Write},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    time::Instant,
};
mod capture;

/// End timestamps relative to the beginning of a tick. A zero value means
/// that the event did not occur. CPU command submission can block on EGL.
#[derive(Default)]
struct Frame {
    refresh: i32,
    active: bool,
    tick: u128,
    scene: u128,
    render: u128,
    readback: u128,
    submit: u128,
    image: bool,
}

pub(super) struct Trace {
    output: Option<BufWriter<File>>,
    capture: Option<capture::Recorder>,
    origin: Instant,
    start: Instant,
    first_input: Option<Instant>,
    inputs: usize,
    row: usize,
    frame: Frame,
}

impl Trace {
    pub fn open() -> io::Result<Self> {
        let start = Instant::now();
        let mut output = None;
        let mut capture = None;
        if let Some(dir) = std::env::var_os("MATERIALAND_NESTED_TRACE") {
            let path = PathBuf::from(dir);
            let count = std::env::var("MATERIALAND_NESTED_CAPTURE")
                .ok()
                .map(|s| s.parse::<usize>())
                .transpose()
                .map_err(io::Error::other)?
                .unwrap_or(0);
            if count > 480 {
                return Err(io::Error::other("capture exceeds 480 frames"));
            }
            // Exclusive directory, never append to an existing run. Do not
            // propagate inspection settings to applications we start.
            std::env::remove_var("MATERIALAND_NESTED_TRACE");
            std::env::remove_var("MATERIALAND_NESTED_CAPTURE");
            DirBuilder::new().mode(0o700).create(&path)?;
            let mut writer = BufWriter::new(File::create_new(path.join("frames.csv"))?);
            writeln!(writer,"row,start_us,width,height,millihz,active,inputs,input_us,tick_us,scene_us,render_us,copy_us,submit_us,finish_us,cpu_us,peak_kib,image,windows,page,home_y,dock_y,drawer,shade,style,recents,opening,leaving,widgets,split")?;
            output = Some(writer);
            if count > 0 {
                capture = Some(capture::Recorder::new(path, count)?);
            }
        }
        Ok(Self {
            output,
            capture,
            origin: start,
            start,
            first_input: None,
            inputs: 0,
            row: 0,
            frame: Frame::default(),
        })
    }

    pub fn input(&mut self) {
        self.inputs += 1;
        self.first_input.get_or_insert_with(Instant::now);
    }

    pub fn tick(&mut self, start: Instant, refresh: i32, active: bool) {
        self.start = start;
        self.frame = Frame {
            refresh,
            active,
            tick: start.elapsed().as_micros(),
            ..Default::default()
        };
    }

    pub fn scene(&mut self) {
        self.frame.scene = self.start.elapsed().as_micros();
    }

    pub fn render(
        &mut self,
        renderer: &mut GlesRenderer,
        buffer: &GlesTarget<'_>,
        size: Size<i32, Physical>,
        damage: bool,
    ) {
        self.frame.render = self.start.elapsed().as_micros();
        if damage {
            if let Some(recorder) = &mut self.capture {
                match recorder.queue(renderer, buffer, size, self.row) {
                    Ok(queued) => self.frame.image = queued,
                    Err(error) => {
                        tracing::warn!(%error, "stopping nested frame capture");
                        self.capture = None;
                    }
                }
            }
        }
        self.frame.readback = self.start.elapsed().as_micros();
    }

    pub fn submit(&mut self, renderer: &mut GlesRenderer) {
        self.frame.submit = self.start.elapsed().as_micros();
        if let Some(recorder) = &mut self.capture {
            if let Err(error) = recorder.after_swap(renderer) {
                tracing::warn!(%error, "could not read nested frame");
                self.capture = None;
                self.frame.image = false;
            }
        }
    }

    pub fn finish(&mut self, state: &State) -> io::Result<()> {
        let Some(out) = &mut self.output else {
            return Ok(());
        };
        let f = &self.frame;
        let finish = self.start.elapsed().as_micros();
        let input = self
            .first_input
            .take()
            .map_or(0, |time| time.duration_since(self.origin).as_micros());
        let (cpu, peak) = usage();
        let (open, close) = state.shell.window_progress();
        let size = state.display.size;
        let shell = &state.shell;
        writeln!(out,"{},{},{},{},{},{},{},{input},{},{},{},{},{},{finish},{cpu},{peak},{},{},{:.6},{:.3},{:.3},{:.5},{:.5},{:.5},{:.5},{open:.5},{close:.5},{},{}",
            self.row,self.start.duration_since(self.origin).as_micros(), size.w, size.h,
            f.refresh, f.active as u8, self.inputs, f.tick, f.scene, f.render, f.readback, f.submit,
            f.image as u8,state.windows.space.elements().count(),
            shell.home_page_position(), shell.home_offset(), shell.dock_rect(size.w as f32, size.h as f32, 1).y,
            shell.launcher_progress(), shell.quick_settings_progress(), shell.style_progress(),
            state.overview.progress(),shell.editing_widgets() as u8, state.split.is_some() as u8)?;
        self.inputs = 0;
        self.row += 1;
        if !f.active || self.row.is_multiple_of(32) {
            out.flush()?;
        }
        if self.row >= 100_000 {
            self.output = None;
            self.capture = None;
        }
        Ok(())
    }
}

#[allow(clippy::unnecessary_cast)] // libc time_t and long vary by target.
fn usage() -> (i64, i64) {
    // SAFETY: getrusage initializes a single writable rusage on success.
    let mut usage = std::mem::MaybeUninit::uninit();
    let status = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if status != 0 {
        return (0, 0);
    }
    let r = unsafe { usage.assume_init() };
    let us = |t: libc::timeval| t.tv_sec as i64 * 1_000_000 + t.tv_usec as i64;
    (us(r.ru_utime) + us(r.ru_stime), r.ru_maxrss as i64)
}
