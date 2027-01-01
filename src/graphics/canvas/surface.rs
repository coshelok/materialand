//! Surface.
use super::*;

#[cfg(test)]
thread_local! {
    static PREVIEW_SIZES: std::cell::RefCell<std::collections::HashMap<usize, (u32, u32)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

impl Surface {
    pub fn new(width: u32, height: u32) -> Self {
        let pixmap = Pixmap::new(width.max(1), height.max(1)).expect("allocate surface");
        Self { pixmap }
    }

    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    pub fn duplicate(&self) -> Self {
        Self {
            pixmap: self.pixmap.clone(),
        }
    }

    pub fn clear(&mut self, color: Color) {
        self.pixmap.fill(color);
    }

    pub fn to_memory_buffer(&self) -> MemoryRenderBuffer {
        let buffer = MemoryRenderBuffer::from_slice(
            self.pixmap.data(),
            Fourcc::Abgr8888,
            (self.pixmap.width() as i32, self.pixmap.height() as i32),
            1,
            Transform::Normal,
            None,
        );
        #[cfg(test)]
        if std::env::var_os("MATERIALAND_PREVIEW_TRACK_BUFFERS").is_some() {
            let mut clone = buffer.clone();
            clone
                .render()
                .draw::<_, ()>(|pixels| {
                    PREVIEW_SIZES.with(|sizes| {
                        sizes.borrow_mut().insert(
                            pixels.as_ptr() as usize,
                            (self.pixmap.width(), self.pixmap.height()),
                        );
                    });
                    Ok(vec![])
                })
                .unwrap();
        }
        buffer
    }

    #[cfg(test)]
    pub(crate) fn preview_buffer_size(buffer: &mut MemoryRenderBuffer) -> Option<(u32, u32)> {
        let mut size = None;
        buffer
            .render()
            .draw::<_, ()>(|pixels| {
                size = PREVIEW_SIZES
                    .with(|sizes| sizes.borrow().get(&(pixels.as_ptr() as usize)).copied());
                Ok(vec![])
            })
            .unwrap();
        size
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        self.pixmap.data_mut()
    }
}
