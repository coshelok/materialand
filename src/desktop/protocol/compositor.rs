//! Buffer commits are the only authority for mapping client windows.
use super::super::*;
impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }
    fn client_compositor_state<'a>(
        &self,
        client: &'a smithay::reexports::wayland_server::Client,
    ) -> &'a CompositorClientState {
        &client
            .get_data::<ClientState>()
            .expect("registered Wayland client")
            .compositor_state
    }
    fn commit(&mut self, surface: &WlSurface) {
        smithay::backend::renderer::utils::on_commit_buffer_handler::<Self>(surface);
        self.popup_manager.commit(surface);
        let mut root = surface.clone();
        while let Some(parent) = compositor::get_parent(&root) {
            root = parent;
        }
        if let Some(PopupKind::Xdg(popup)) = self.popup_manager.find_popup(surface) {
            if !popup.is_initial_configure_sent() {
                self.unconstrain_popup(&popup);
                let _ = popup.send_configure();
            }
        }
        let window = self
            .windows
            .props
            .keys()
            .find(|w| w.wl_surface().as_deref() == Some(&root))
            .cloned();
        if let Some(window) = window {
            window.on_commit();
            if let Some(toplevel) = window.toplevel() {
                if !toplevel.is_initial_configure_sent() {
                    self.prepare_initial_tablet_window(&window);
                    toplevel.send_configure();
                }
            }
            if self.window_has_content(&window) {
                self.commit_mode_placement(&window);
                if !self.window_props(&window).minimized {
                    if self.windows.space.element_location(&window).is_none() {
                        self.shell.dock_items.take();
                        let location = self
                            .initial_tablet_location(&window)
                            .unwrap_or_else(|| self.next_location());
                        let app_id = self.window_meta(&window).app_id;
                        if self.shell.take_background_launch(&app_id) {
                            // Home or Back won the race with a cold startup.
                            // Keep the task restorable without mapping, focusing
                            // or animating an unseen window for a single frame.
                            self.props_mut(&window).minimized_location = Some(location);
                            self.windows.recent.retain(|w| w != &window);
                            let recent = &mut self.windows.recent;
                            let i = recent
                                .len()
                                .saturating_sub(usize::from(self.windows.focused.is_some()));
                            recent.insert(i, window.clone());
                            self.minimize_window(&window);
                            return;
                        }
                        self.overview.close(self.shell.reduce_motion);
                        self.windows
                            .space
                            .map_element(window.clone(), location, false);
                        self.shell.on_window_mapped(&window, &app_id);
                        let serial = self.next_serial();
                        self.focus_window(Some(window.clone()), serial);
                    }
                    self.commit_resize(&window);
                    if surface == &root && self.split_member(&window) {
                        self.split_commit(&window);
                    }
                    self.reconcile_window_placement(&window);
                }
            } else {
                if self.windows.space.element_location(&window).is_some() {
                    self.shell.dock_items.take();
                }
                self.windows.space.unmap_elem(&window);
                if self.split_member(&window) {
                    self.release_split(Some(&window));
                }
                crate::input::switcher::remove(self, &window);
                self.shell.on_window_destroyed(&window);
                self.windows.pending_resize.remove(&window);
                self.windows.pending_mode.remove(&window);
                if self.interaction.window() == Some(&window) {
                    if let Some(button) = self.interaction.button() {
                        self.finish_interaction(button);
                    }
                }
                if self.windows.focused.as_ref() == Some(&window) {
                    let next = self.windows.space.elements().last().cloned();
                    let serial = self.next_serial();
                    self.focus_window(next, serial);
                }
            }
        }
        self.windows.space.refresh();
    }
}
