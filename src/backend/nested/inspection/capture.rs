//! Bounded, opt-in readback for visual review. Only the nested target
//! is copied. Skip a capture before touching GL if both buffers are busy.
use super::*;
use image::{
    codecs::png::{CompressionType, FilterType, PngEncoder},
    ExtendedColorType, ImageEncoder,
};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{gles::GlesMapping, ExportMem},
    },
    utils::Rectangle,
};
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread::{self, JoinHandle},
};

struct Picture {
    number: usize,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

pub(super) struct Recorder {
    worker: Option<JoinHandle<io::Result<()>>>,
    send: Option<SyncSender<Picture>>,
    free: Receiver<Vec<u8>>,
    remaining: usize,
    pending: Option<(GlesMapping, Picture)>,
}

impl Recorder {
    pub fn new(path: PathBuf, remaining: usize) -> io::Result<Self> {
        let (send, jobs) = mpsc::sync_channel::<Picture>(2);
        let (recycle, free) = mpsc::sync_channel(2);
        for _ in 0..2 {
            recycle.send(Vec::new()).map_err(io::Error::other)?;
        }
        let worker = thread::Builder::new()
            .name("frame-writer".into())
            .spawn(move || {
                for pic in jobs {
                    let file = File::create_new(path.join(format!("{:06}.png", pic.number)))?;
                    let mut out = BufWriter::new(file);
                    PngEncoder::new_with_quality(
                        &mut out,
                        CompressionType::Fast,
                        FilterType::NoFilter,
                    )
                    .write_image(&pic.pixels, pic.width, pic.height, ExtendedColorType::Rgba8)
                    .map_err(io::Error::other)?;
                    out.flush()?;
                    if recycle.send(pic.pixels).is_err() {
                        break;
                    }
                }
                Ok(())
            })?;
        Ok(Self {
            worker: Some(worker),
            send: Some(send),
            free,
            remaining,
            pending: None,
        })
    }

    pub fn queue(
        &mut self,
        renderer: &mut GlesRenderer,
        buffer: &GlesTarget<'_>,
        size: Size<i32, Physical>,
        number: usize,
    ) -> crate::Result<bool> {
        if self.remaining == 0 || size.w != 1920 || size.h != 1080 {
            return Ok(false);
        }
        let pixels = match self.free.try_recv() {
            Ok(pixels) => pixels,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let mapping = renderer.copy_framebuffer(
            buffer,
            Rectangle::from_size((size.w, size.h).into()),
            Fourcc::Abgr8888,
        )?;
        self.pending = Some((
            mapping,
            Picture {
                number,
                width: size.w as u32,
                height: size.h as u32,
                pixels,
            },
        ));
        Ok(true)
    }

    // Smithay maps the pixel buffer in a surfaceless EGL context. Doing
    // that before swap_buffers detaches the nested back buffer.
    pub fn after_swap(&mut self, renderer: &mut GlesRenderer) -> crate::Result<()> {
        let Some((mapping, mut picture)) = self.pending.take() else {
            return Ok(());
        };
        let data = renderer.map_texture(&mapping)?;
        let stride = picture.width as usize * 4;
        if data.len() != stride * picture.height as usize {
            return Err("unexpected framebuffer pitch".into());
        }
        // The Winit target uses Transform::Flipped180.
        picture.pixels.clear();
        picture.pixels.reserve(data.len());
        for row in data.chunks_exact(stride).rev() {
            picture.pixels.extend_from_slice(row);
        }
        self.send.as_ref().unwrap().try_send(picture)?;
        self.remaining -= 1;
        Ok(())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.send.take();
        match self.worker.take().unwrap().join() {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error,"could not save nested frame"),
            Err(_) => tracing::warn!("frame writer stopped unexpectedly"),
        }
    }
}
