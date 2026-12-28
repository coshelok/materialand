//! Real SHM clients through scene assembly, retained damage, GPU sampling and readback.
use super::*;
use smithay::backend::{
    allocator::Fourcc,
    egl::{EGLContext, EGLDevice, EGLDisplay},
    renderer::{
        damage::OutputDamageTracker,
        gles::{GlesRenderer, GlesTexture},
        Bind, Color32F, ExportMem, Offscreen,
    },
};

#[test]
#[ignore = "requires Wayland sendmsg and a hardware or software EGL device"]
fn switcher_composites_the_right_clients_and_erases_the_panel_on_escape() {
    let mut h = Harness::new();
    h.window("Notes", 40);
    let b = h.window("Editor", 130);
    let c = h.window("Terminal", 220);
    h.state.minimize_window(&b);
    h.state.cursor = (65., 65.).into();
    h.pump();
    h.key(64, true);
    h.tap(23);

    let size = h.state.display.size.to_physical(1);
    let device = EGLDevice::enumerate().unwrap().next().unwrap();
    // This thread owns the offscreen display and current GL context.
    let display = unsafe { EGLDisplay::new(device) }.unwrap();
    let context = EGLContext::new(&display).unwrap();
    let mut renderer = unsafe { GlesRenderer::new(context) }.unwrap();
    let mut texture: GlesTexture = renderer
        .create_buffer(Fourcc::Abgr8888, (size.w, size.h).into())
        .unwrap();
    let mut tracker = OutputDamageTracker::new(size, 1., Transform::Flipped180);
    let mut capture = |state: &mut State, age| {
        state.validate_imports(&mut renderer);
        let elements = crate::graphics::scene::build_ui(state, &mut renderer, size);
        let mut target = renderer.bind(&mut texture).unwrap();
        let result = tracker
            .render_output(&mut renderer, &mut target, age, &elements, Color32F::BLACK)
            .unwrap();
        result.sync.wait().unwrap();
        let mapping = renderer
            .copy_framebuffer(
                &target,
                Rectangle::from_size((size.w, size.h).into()),
                Fourcc::Abgr8888,
            )
            .unwrap();
        renderer.map_texture(&mapping).unwrap().to_vec()
    };
    let pixel = |data: &[u8], x: f32, y: f32| -> [u8; 4] {
        let start = ((size.h - 1 - y as i32) * size.w + x as i32) as usize * 4;
        data[start..start + 4].try_into().unwrap()
    };
    let spec = ThemeSpec::default();
    for (age, selected, theme) in [
        (0, 1, spec.light()),
        (1, 2, spec.light()),
        (1, 0, spec.dark()),
    ] {
        h.state.theme = theme;
        let picker = h.state.switcher.as_ref().unwrap();
        assert_eq!(picker.selected, selected);
        let layout = picker.layout(h.state.display.size);
        let data = capture(&mut h.state, age);
        for (i, blue) in [220, 130, 40].into_iter().enumerate() {
            let r = layout.preview(i).unwrap();
            let body = pixel(&data, r.x + r.w * 0.5, r.y + r.h * 0.5);
            assert_eq!(body, [120, 80, blue, 255], "client at card {i}");
            assert_ne!(pixel(&data, r.x, r.y), body, "preview corner");
            let card = layout.card(i);
            let tint = if i == selected {
                theme.primary_container
            } else {
                theme.surface_container_low
            }
            .to_color_u8();
            assert_eq!(
                pixel(&data, card.x + 60., card.bottom() - 7.),
                [tint.red(), tint.green(), tint.blue(), 255],
                "selection tint at {i}"
            );
        }
        assert!(h.state.window_props(&b).minimized);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&c));
        h.tap(23);
    }
    h.tap(9);
    h.key(64, false);
    let data = capture(&mut h.state, 1);
    assert_eq!(pixel(&data, 960., 540.), [120, 80, 220, 255]);
}
