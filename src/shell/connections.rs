//! Audio, network and paired-device controls inside the system shade.
use super::*;

impl Shell {
    pub fn invalidate_sound_page(&mut self) {
        self.status_revision = self.status_revision.wrapping_add(1);
    }

    pub fn connection_count(&self, page: QuickAction) -> usize {
        match page {
            QuickAction::Sound => self.sound.outputs.len(),
            QuickAction::Wifi => self.system_status.networks.len(),
            QuickAction::Bluetooth => self.system_status.devices.len(),
            _ => 0,
        }
    }

    pub fn set_system_status(&mut self, status: crate::system::Status) {
        for (action, on) in [
            (QuickAction::Wifi, status.wifi.enabled),
            (QuickAction::Bluetooth, status.bluetooth.enabled),
        ] {
            let spring = &mut self.switches[quick_action_index(action)];
            spring.set_target(if on { 1.0 } else { 0.0 });
            if self.reduce_motion {
                spring.finish();
            }
        }
        if self.system_status != status {
            self.status_revision = self.status_revision.wrapping_add(1);
        }
        self.system_status = status;
    }
}

impl Shell {
    pub(super) fn paint_connections(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        rect: RectF,
        pad: f32,
    ) {
        let sound = self.connection_page == Some(QuickAction::Sound);
        let wifi = self.connection_page == Some(QuickAction::Wifi);
        let top = connection_content_top();
        let row_h = config::design().power.row_height;
        let heading = fit_text(
            fonts,
            TextStyle::title_small(),
            if sound {
                ui("Open sound settings", "Открыть настройки звука")
            } else if wifi {
                ui(
                    "Wi-Fi networks · Open connection settings",
                    "Сети Wi-Fi · Настройки подключения",
                )
            } else {
                ui(
                    "Paired devices · Open pairing settings",
                    "Устройства · Настройки сопряжения",
                )
            },
            rect.w - 48.0,
        );
        fonts.draw_text_role(
            layer,
            pad + 24.0,
            pad + top,
            TextStyle::title_small(),
            &heading,
            theme.primary,
        );
        let mut body = Surface::new(layer.pixmap.width(), layer.pixmap.height());
        let labels: Vec<_> = if sound {
            self.sound
                .outputs
                .iter()
                .map(|output| {
                    let name = if output.description.is_empty() {
                        &output.name
                    } else {
                        &output.description
                    };
                    let status = if self.sound.pending.as_ref() == Some(&output.name) {
                        ui("Switching…", "Переключение…")
                    } else if output.name == self.sound.current {
                        ui("Current output", "Текущий аудиовыход")
                    } else {
                        ui("Use this output", "Выбрать это устройство")
                    };
                    (name.clone(), status.into())
                })
                .collect()
        } else if wifi {
            self.system_status
                .networks
                .iter()
                .map(|n| {
                    (
                        n.ssid.clone(),
                        format!(
                            "{}% · {}{}",
                            n.signal,
                            if n.active {
                                ui("Connected", "Подключено")
                            } else if n.secure {
                                ui("Secured", "Защищённая сеть")
                            } else {
                                ui("Open", "Открытая сеть")
                            },
                            if n.secure && !n.active {
                                ui(
                                    " · Use settings for passwords",
                                    " · Введите пароль в настройках",
                                )
                            } else {
                                ""
                            }
                        ),
                    )
                })
                .collect()
        } else {
            self.system_status
                .devices
                .iter()
                .map(|d| {
                    (
                        d.name.clone(),
                        if d.connected {
                            ui(
                                "Connected · Click to disconnect",
                                "Подключено · Нажмите для отключения",
                            )
                        } else {
                            ui(
                                "Paired · Click to connect",
                                "Сопряжено · Нажмите для подключения",
                            )
                        }
                        .into(),
                    )
                })
                .collect()
        };
        if labels.is_empty() {
            fonts.draw_text_role(
                &mut body,
                pad + 24.0,
                pad + top + 56.0,
                TextStyle::body_medium(),
                if sound {
                    if self.sound.error.is_some() {
                        ui("Audio unavailable", "Звук недоступен")
                    } else if self.sound.loading {
                        ui("Loading outputs…", "Поиск аудиоустройств…")
                    } else {
                        ui("No audio outputs", "Нет аудиоустройств")
                    }
                } else if wifi {
                    ui("No networks available", "Нет доступных сетей")
                } else {
                    ui("No paired devices", "Нет сопряжённых устройств")
                },
                theme.on_surface_variant,
            );
        }
        for (i, (name, status)) in labels.iter().enumerate() {
            let y = pad + top + 48.0 + i as f32 * row_h - self.shade_scroll;
            body.fill_round_rect(
                pad + 24.0,
                y + 2.0,
                rect.w - 48.0,
                row_h - 4.0,
                material::CARD_RADIUS / 2.0,
                theme.surface_container_high,
            );
            fonts.draw_icon_centered(
                &mut body,
                pad + 48.0,
                y + row_h / 2.0,
                if sound {
                    if self.sound.outputs[i].name == self.sound.current {
                        "check_circle"
                    } else {
                        "volume_up"
                    }
                } else if wifi {
                    "wifi"
                } else {
                    "bluetooth"
                },
                24.0,
                theme.primary,
            );
            let text_width = (rect.w - 136.0).max(1.0);
            let name = fit_text(fonts, material::body(), name, text_width);
            fonts.draw_text_role(
                &mut body,
                pad + 76.0,
                y + 4.0,
                material::body(),
                &name,
                theme.on_surface,
            );
            let status = fit_text(fonts, material::label(), status, text_width);
            fonts.draw_text_role(
                &mut body,
                pad + 76.0,
                y + 28.0,
                material::label(),
                &status,
                theme.on_surface_variant,
            );
        }
        let viewport = round_rect_path(
            pad,
            pad + top + 48.0,
            rect.w,
            (rect.h - top - 48.0).max(1.0),
            0.0,
        );
        let rounded = round_rect_path(pad, pad, rect.w, rect.h, config::design().shape.extra_large);
        layer.blit_intersection(&body, &[&viewport, &rounded]);
        let error = if sound {
            self.sound.error
        } else {
            self.system_status.error.as_deref()
        };
        if let Some(error) = error {
            let error = fit_text(fonts, TextStyle::body_small(), error, rect.w - 48.0);
            fonts.draw_text_role(
                layer,
                pad + 24.0,
                pad + rect.h - 22.0,
                TextStyle::body_small(),
                &error,
                theme.error,
            );
        }
    }
}
