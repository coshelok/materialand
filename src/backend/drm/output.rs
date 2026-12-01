//! Output.
use super::*;

impl Backend {
    pub(super) fn attach_output(
        &mut self,
        state: &mut State,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let PendingGpu {
            path,
            dev_id,
            device,
            notifier,
            gbm,
            mut renderer,
            connector,
            crtc,
            mode,
        } = pending;

        // The output must carry the real mode before the DRM compositor starts
        // tracking it: `OutputModeSource` reads the mode of the Output.
        let info = device.get_connector(connector, false)?;
        let (name, physical) = connector_identity(&info);
        state.set_output_identity(name.clone(), physical);
        state.set_output_mode(to_output_mode(mode));

        state.advertise_formats(renderer.dmabuf_formats().iter().copied().collect());
        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let exporter = GbmFramebufferExporter::new(gbm.clone(), None);
        let formats = renderer
            .dmabuf_formats()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        let mut manager: Manager = DrmOutputManager::new(
            device,
            allocator,
            exporter,
            Some(gbm.clone()),
            [Fourcc::Argb8888, Fourcc::Xrgb8888],
            formats,
        );

        // The initial commit paints black; the first real frame follows right
        // after through the normal render path.
        let mut elements: DrmOutputRenderElements<GlesRenderer, ui::UiElement> =
            DrmOutputRenderElements::new();
        elements.add_output(
            &crtc,
            smithay::backend::renderer::Color32F::BLACK,
            std::iter::empty(),
        );

        let drm_output = manager.initialize_output(
            crtc,
            mode,
            &[connector],
            OutputModeSource::from(&state.display.handle),
            None,
            &mut renderer,
            &elements,
        )?;
        tracing::info!(
            device = %path.display(),
            connector = ?connector,
            mode = ?mode.name(),
            refresh_hz = f64::from(to_output_mode(mode).refresh) / 1000.0,
            "output initialized"
        );

        let token = self
            .handle
            .insert_source(notifier, |event, _, app: &mut App| on_drm_event(app, event))?;
        self.sources.drm = Some(token);
        let night_light = color::NightLight::new(manager.device(), crtc);
        state.shell.night_light_available = night_light.is_some();
        if night_light.is_none() && state.shell.night_light_on {
            state.shell.toggle_night_light();
        }
        let backlight = backlight::Backlight::new(&path, &name);
        state.shell.brightness_available = backlight.is_some();
        state.shell.brightness_error = false;
        if let Some(value) = backlight.as_ref().and_then(|b| b.current()) {
            state.brightness = value;
        }
        self.gpu = Some(Gpu {
            night_light,
            backlight,
            path,
            dev_id,
            manager,
            renderer,
            output: OutputState {
                rollback: None,
                drm: drm_output,
                crtc,
                connector,
                mode,
                frame: FrameState::default(),
            },
        });
        Ok(())
    }
}

impl Backend {
    pub(super) fn refresh_output(&mut self, state: &mut State, device_id: u64) {
        if !self.active {
            return;
        }
        if let Some(gpu) = &self.gpu {
            if gpu.dev_id != device_id {
                return;
            }
            if pick_connector(gpu.manager.device()).is_some_and(|(connector, crtc, _)| {
                connector == gpu.output.connector && crtc == gpu.output.crtc
            }) {
                if let Ok(info) = gpu
                    .manager
                    .device()
                    .get_connector(gpu.output.connector, false)
                {
                    let (name, physical) = connector_identity(&info);
                    if info.modes().contains(&gpu.output.mode)
                        && state.output_identity_matches(&name, &physical)
                    {
                        return;
                    }
                }
            }
        }
        self.drop_gpu();
        self.resume(state);
    }
}

fn connector_identity(info: &connector::Info) -> (String, smithay::output::PhysicalProperties) {
    let name = info.to_string();
    let size = physical_size(info.size());
    (
        name.clone(),
        smithay::output::PhysicalProperties {
            size: size.into(),
            subpixel: info.subpixel().into(),
            make: "Unknown".into(),
            model: name,
        },
    )
}

/// Missing or invalid millimeter sizes stay unknown; never invent a diagonal.
fn physical_size(size: Option<(u32, u32)>) -> (i32, i32) {
    match size {
        Some((w, h)) if w > 0 && h > 0 && w <= i32::MAX as u32 && h <= i32::MAX as u32 => {
            (w as i32, h as i32)
        }
        _ => (0, 0),
    }
}

impl Gpu {
    fn switch_timing(&mut self, state: &mut State, mode: control::Mode) -> Result<(), String> {
        let mut elements: DrmOutputRenderElements<GlesRenderer, ui::UiElement> =
            DrmOutputRenderElements::new();
        elements.add_output(
            &self.output.crtc,
            smithay::backend::renderer::Color32F::BLACK,
            std::iter::empty(),
        );
        self.output
            .drm
            .use_mode(mode, &mut self.renderer, &elements)
            .map_err(|e| e.to_string())?;
        self.output.mode = mode;
        state.set_output_mode(to_output_mode(mode));
        Ok(())
    }
    pub(super) fn revert_expired(&mut self, state: &mut State) -> bool {
        if let Some((deadline, original)) = self.output.rollback {
            if Instant::now() >= deadline {
                match self.switch_timing(state, original) {
                    Ok(()) => self.output.rollback = None,
                    Err(e) => {
                        tracing::warn!(%e,"retrying display mode rollback");
                        self.output.rollback =
                            Some((Instant::now() + Duration::from_secs(1), original));
                    }
                }
                return true;
            }
        }
        false
    }
    pub(super) fn settings(
        &mut self,
        args: &serde_json::Value,
        state: &mut State,
    ) -> Result<serde_json::Value, String> {
        use serde_json::json;
        let info = self
            .manager
            .device()
            .get_connector(self.output.connector, false)
            .map_err(|e| e.to_string())?;
        let triple = |mode: control::Mode| {
            let m = to_output_mode(mode);
            [m.size.w, m.size.h, m.refresh]
        };
        match args["op"].as_str() {
            Some("display") => {
                let [width, height, refresh] = triple(self.output.mode);
                let mut modes: Vec<_> = info.modes().iter().copied().map(triple).collect();
                modes.sort_unstable();
                modes.dedup();
                Ok(
                    json!({"width":width,"height":height,"refresh":refresh,"modes":modes,"nested":false,"pending":self.output.rollback.is_some()}),
                )
            }
            Some("mode") => {
                let requested: [i32; 3] =
                    serde_json::from_value(args["mode"].clone()).map_err(|e| e.to_string())?;
                let mode = info
                    .modes()
                    .iter()
                    .find(|m| triple(**m) == requested)
                    .ok_or("unsupported display timing")?;
                let original = self
                    .output
                    .rollback
                    .map_or(self.output.mode, |(_, mode)| mode);
                self.switch_timing(state, *mode)?;
                self.output.rollback = Some((Instant::now() + Duration::from_secs(15), original));
                Ok(json!(true))
            }
            Some("confirm") => {
                self.output
                    .rollback
                    .take()
                    .ok_or("no unconfirmed display mode")?;
                Ok(json!(true))
            }
            _ => Err("unknown settings request".into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connector_millimeters_are_preserved_without_a_fabricated_fallback() {
        assert_eq!(physical_size(Some((344, 194))), (344, 194));
        assert_eq!(physical_size(None), (0, 0));
        assert_eq!(physical_size(Some((0, 194))), (0, 0));
        assert_eq!(physical_size(Some((u32::MAX, 194))), (0, 0));
    }
}
