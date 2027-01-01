use super::*;

#[test]
fn spring_settles_at_target() {
    let mut s = Spring::spatial(0.0);
    s.set_target(1.0);
    let mut steps = 0;
    while s.step(1.0 / 60.0) {
        steps += 1;
        assert!(steps < 600, "spring failed to settle");
    }
    assert!((s.value() - 1.0).abs() < 1e-3);
}

#[test]
fn settled_spring_reports_inactive() {
    let mut s = Spring::spatial(0.3);
    assert!(
        !s.step(1.0 / 60.0),
        "an idle spring must not request frames"
    );
    assert!(s.settled());
}

#[test]
fn spatial_springs_settle() {
    for mut s in [
        Spring::at(0.0, 1400.0, 0.9), // spatial fast
        Spring::at(0.0, 700.0, 0.9),  // spatial default
        Spring::at(0.0, 300.0, 0.9),  // spatial slow
    ] {
        s.set_target(1.0);
        let mut steps = 0;
        while s.step(1.0 / 60.0) {
            steps += 1;
            assert!(steps < 1200, "spatial spring failed to settle");
        }
        assert!(s.settled());
    }
}

#[test]
fn effects_springs_never_overshoot() {
    for mut s in [
        Spring::at(0.0, 3800.0, 1.0), // effects fast
        Spring::at(0.0, 1600.0, 1.0), // effects default
        Spring::at(0.0, 800.0, 1.0),  // effects slow
    ] {
        s.set_target(1.0);
        for _ in 0..900 {
            s.step(1.0 / 60.0);
            assert!(
                s.value() <= 1.0 + 1e-3,
                "critically damped spring overshot: {}",
                s.value()
            );
        }
    }
}

#[test]
fn expressive_motion_bounces_while_effects_stay_bounded() {
    let mut spatial = Spring::spatial(0.0);
    let mut effects = Spring::effects(0.0);
    spatial.set_target(1.0);
    effects.set_target(1.0);
    let mut peak = 0.0_f32;
    for _ in 0..120 {
        spatial.step(1.0 / 120.0);
        effects.step(1.0 / 120.0);
        peak = peak.max(spatial.value());
        assert!((0.0..=1.0).contains(&effects.value()));
    }
    assert!(
        peak > 1.025 && peak < crate::config::design().motion.overshoot_limit,
        "controlled overshoot: {peak}"
    );
    assert!(spatial.settled() && effects.settled());
}

#[test]
fn spring_settles_at_large_pixel_coordinates_even_at_high_refresh() {
    for damping in [0.76, 1.0, 1.8] {
        let mut spring = Spring::at(8000.0, 220.0, damping);
        spring.set_target(8100.0);
        for _ in 0..3600 {
            if !spring.step(1.0 / 360.0) {
                break;
            }
        }
        assert!(spring.settled());
        assert_eq!(spring.value(), 8100.0);
        assert_eq!(spring.velocity(), 0.0);
    }
}

#[test]
fn ripple_reaches_its_configured_radius_response_across_frame_rates() {
    let duration = crate::config::design().motion.ripple_duration;
    for frames in [1, 21, 50, 84] {
        let mut ripple = Spring::ripple();
        ripple.set_target(1.0);
        for _ in 0..frames {
            let previous = ripple.value();
            ripple.step(duration / frames as f32);
            assert!((previous..=1.0).contains(&ripple.value()));
        }
        assert!((ripple.value() - 0.99).abs() < 0.0001);
        assert!(!ripple.step(5.0));
        assert_eq!(ripple.value(), 1.0);
    }
}

#[test]
fn spring_trajectory_is_independent_of_refresh_and_frame_partitioning() {
    fn advance(s: &mut Spring, duration: f32, hz: f32) {
        let n = (duration * hz).floor() as usize;
        for _ in 0..n {
            s.step(1.0 / hz);
        }
        s.step((duration - n as f32 / hz).max(0.0));
    }
    for damping in [0.68, 1.0, 1.4] {
        let mut reference = Spring::at(0.0, 300.0, damping);
        reference.set_target(100.0);
        advance(&mut reference, 0.17, 240.0);
        reference.set_target(-40.0);
        advance(&mut reference, 0.23, 240.0);
        for hz in [
            10.0, 15.0, 30.0, 59.94, 60.0, 90.0, 120.0, 144.0, 165.0, 360.0,
        ] {
            let mut actual = Spring::at(0.0, 300.0, damping);
            actual.set_target(100.0);
            advance(&mut actual, 0.17, hz);
            actual.set_target(-40.0);
            advance(&mut actual, 0.23, hz);
            assert!(
                (actual.value() - reference.value()).abs() < 0.002,
                "different trajectory at {hz} Hz, damping {damping}"
            );
        }
    }
}

#[test]
fn analytic_spring_handles_stalls_and_invalid_steps_without_poisoning_state() {
    for damping in [0.68, 1.0, 1.4] {
        let mut spring = Spring::at(0.0, 300.0, damping);
        spring.set_target(1.0);
        for dt in [f32::NAN, f32::INFINITY, -1.0, 0.0] {
            assert!(spring.step(dt));
            assert_eq!(spring.value(), 0.0);
        }
        assert!(!spring.step(60.0));
        assert_eq!(spring.value(), 1.0);
    }
}

#[test]
fn panel_retarget_preserves_pose_and_momentum() {
    let mut spring = Spring::at(0.0, 380.0, 0.72);
    spring.set_panel_target(true, 380.0, 0.72);
    spring.step_panel(0.04);
    let before = spring.value();
    let mut uninterrupted = spring;
    spring.set_panel_target(false, 380.0, 0.72);
    assert_eq!(spring.value(), before);
    let dt = 0.00001;
    spring.step_panel(dt);
    uninterrupted.step_panel(dt);
    let old_velocity = (uninterrupted.value() - before) / dt;
    let new_velocity = (spring.value() - before) / dt;
    assert!(old_velocity > 0.0 && (old_velocity - new_velocity).abs() < 0.02);
    for _ in 0..10 {
        spring.step_panel(0.008);
    }
    let before = spring.value();
    spring.set_panel_target(true, 380.0, 0.72);
    assert_eq!(spring.value(), before);
    for _ in 0..240 {
        spring.step_panel(1.0 / 120.0);
    }
    assert_eq!(spring.value(), 1.0);
}

#[test]
fn panel_exit_does_not_reappear_even_after_fast_flings() {
    for hz in [30, 60, 90, 120, 144, 240, 360] {
        for velocity in [0.0, -4.0, -40.0] {
            let mut spring = Spring::at(0.15, 380.0, 0.72);
            spring.set_panel_target(false, 380.0, 0.72);
            spring.set_velocity(velocity);
            let mut previous = spring.value();
            for _ in 0..hz * 2 {
                spring.step_panel(1.0 / hz as f32);
                assert!(spring.value() >= 0.0 && spring.value() <= previous);
                previous = spring.value();
            }
            assert_eq!(spring.value(), 0.0);
            assert!(spring.settled());
        }
    }
}

#[test]
fn panel_direction_changes_are_independent_of_frame_partitioning() {
    let advance = |s: &mut Spring, count: usize, dt: f32| {
        for _ in 0..count {
            s.step_panel(dt);
        }
    };
    let mut reference = Spring::at(0.0, 380.0, 0.72);
    reference.set_panel_target(true, 380.0, 0.72);
    advance(&mut reference, 1, 0.1);
    reference.set_panel_target(false, 380.0, 0.72);
    advance(&mut reference, 1, 0.1);
    reference.set_panel_target(true, 380.0, 0.72);
    advance(&mut reference, 1, 0.1);
    for count in [3, 6, 9, 12, 24, 36] {
        let mut actual = Spring::at(0.0, 380.0, 0.72);
        for open in [true, false, true] {
            actual.set_panel_target(open, 380.0, 0.72);
            advance(&mut actual, count, 0.1 / count as f32);
        }
        assert!((actual.value() - reference.value()).abs() < 0.00001);
    }
}

#[test]
fn opacity_has_soft_endpoints_and_never_follows_overshoot() {
    assert_eq!(smooth_opacity(-0.1), 0.0);
    assert_eq!(smooth_opacity(1.1), 1.0);
    assert!(smooth_opacity(0.01) < 0.00002);
    assert!(1.0 - smooth_opacity(0.99) < 0.00002);
    let mut last = 0.0;
    for i in 0..=1000 {
        let value = smooth_opacity(i as f32 / 1000.0);
        assert!((0.0..=1.0).contains(&value) && value >= last);
        last = value;
    }
}

#[test]
fn live_retune_preserves_velocity_pose_target_and_settles() {
    for hz in [30., 60., 90., 120., 144., 165., 240.] {
        let mut s = Spring::spatial(0.);
        s.set_target(1.);
        s.step(0.061);
        let before = (s.value(), s.velocity(), s.target());
        s.retune(Spring::responsive(0.).scaled(1.4));
        assert_eq!(before, (s.value(), s.velocity(), s.target()));
        s.set_target(0.);
        assert_eq!(before.1, s.velocity());
        for _ in 0..(2. * hz) as usize {
            s.step(1. / hz);
        }
        assert!(!s.step(1. / hz));
        assert_eq!((s.value(), s.velocity()), (0., 0.));
    }
}
