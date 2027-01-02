//! Appearance.
use super::*;

impl State {
    /// Load before the first frame, so saved choices never flash the default theme.
    pub fn load_appearance(&mut self) {
        self.restore_appearance(config::AppearanceStore::at(config::appearance_path()));
    }

    pub(super) fn restore_appearance(&mut self, store: config::AppearanceStore) {
        self.shell.appearance_error = None;
        match store.load(self.current_appearance()) {
            Ok(appearance) => {
                self.theme_spec.variant = appearance.variant;
                self.theme = if appearance.dark {
                    self.theme_spec.dark()
                } else {
                    self.theme_spec.light()
                };
                self.shell.set_reduce_motion(appearance.reduce_motion);
            }
            Err(error) => {
                tracing::warn!(%error, "could not load appearance; using startup defaults");
                self.shell.appearance_error = Some(appearance_error(&error).into());
            }
        }
        self.appearance_writer = config::AppearanceWriter::new(store);
    }

    fn current_appearance(&self) -> config::Appearance {
        config::Appearance {
            dark: self.theme.is_dark,
            variant: self.theme_spec.variant,
            reduce_motion: self.shell.reduce_motion,
        }
    }

    pub fn save_appearance(&mut self) {
        self.queue_appearance(self.current_appearance().into());
    }

    pub fn edit_style(&mut self, choice: crate::shell::StyleChoice) {
        let changes = choice.edits();
        let mut next = (*config::design()).clone();
        if let Some(name) = changes.wallpaper {
            next.android.wallpaper = name.into();
        }
        if let Some(clock) = changes.clock {
            next.android.clock = clock.into();
        }
        if let Some(show) = changes.show_timer {
            next.android.show_timer = show;
        }
        if let Some(show) = changes.show_player {
            next.android.show_player = show;
        }
        if let Some(mode) = changes.color_mode {
            next.appearance.color_mode = mode.into();
        }
        config::install_design(next);
        if changes.wallpaper.is_some() {
            self.shell.invalidate_wallpaper();
        }
        self.queue_appearance(changes);
    }

    pub(crate) fn apply_tile_edits(&mut self, edits: config::AppearanceEdits) {
        let mut next = (*config::design()).clone();
        if let Some(tiles) = &edits.tiles {
            next.android.tiles.clone_from(tiles);
        }
        if let Some(compact) = &edits.compact_tiles {
            next.android.compact_tiles.clone_from(compact);
        }
        config::install_design(next);
        self.shell.reset_shade_scroll();
        self.queue_appearance(edits);
    }

    fn queue_appearance(&mut self, edits: config::AppearanceEdits) {
        if let Err(error) = self.appearance_writer.request(edits) {
            tracing::warn!(%error, "could not save appearance");
            self.shell.appearance_error = Some(appearance_error(&error).into());
        }
    }

    pub fn poll_appearance(&mut self) -> bool {
        let Some(result) = self.appearance_writer.poll() else {
            return false;
        };
        let error = result
            .err()
            .map(|error| appearance_error(&error).to_owned());
        let changed = self.shell.appearance_error != error;
        self.shell.appearance_error = error;
        changed
    }

    #[cfg(test)]
    pub(crate) fn flush_appearance(&self) {
        self.appearance_writer.flush();
    }

    pub fn toggle_reduce_motion(&mut self) {
        self.shell.set_reduce_motion(!self.shell.reduce_motion);
        self.save_appearance();
    }

    pub fn toggle_theme(&mut self, _origin: Point<f64, Logical>) {
        if self.shell.using_system_palette {
            crate::app::settings::open(self);
            return;
        }

        let dark = !self.theme.is_dark;
        self.theme = if dark {
            self.theme_spec.dark()
        } else {
            self.theme_spec.light()
        };

        self.save_appearance();
        // Scene assembly lazily prepares the visible layers once per frame.
        // Rasterising here delays input and also warms hidden desktop chrome.
    }

    pub fn set_variant(&mut self, variant: ColorVariant) {
        let take_local = crate::shell::android_mode() && self.shell.using_system_palette;
        if !take_local && self.theme_spec.variant == variant {
            return;
        }

        if take_local {
            // The importer's next tick must not overwrite an explicit swatch.
            let mut next = (*config::design()).clone();
            next.appearance.palette_source = "local".into();
            next.appearance.variant = variant.name().into();
            config::install_design(next);
            self.shell.using_system_palette = false;
        }
        self.theme_spec.variant = variant;
        self.shell.spec = self.theme_spec;
        self.theme = if self.theme.is_dark {
            self.theme_spec.dark()
        } else {
            self.theme_spec.light()
        };

        self.queue_appearance(config::AppearanceEdits {
            appearance: Some(self.current_appearance()),
            palette_source: take_local.then_some("local"),
            ..Default::default()
        });
    }
}

fn appearance_error(error: &std::io::Error) -> &'static str {
    match error.kind() {
        std::io::ErrorKind::InvalidData => "Config needs repair",
        std::io::ErrorKind::PermissionDenied => "Save permission denied",
        _ => "Appearance not saved",
    }
}
