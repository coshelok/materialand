/// Analytic solution of x″ + 2ζω x′ + ω²(x − target) = 0 for unit mass.
/// Keep subpixel displacements between frames, even at desktop coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    value: f64,
    target: f32,
    velocity: f64,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    /// A spring that has settled at `value`.
    pub fn at(value: f32, stiffness: f32, damping_ratio: f32) -> Self {
        Self {
            value: f64::from(value),
            target: value,
            velocity: 0.0,
            stiffness,
            damping: 2.0 * damping_ratio * stiffness.sqrt(),
        }
    }

    /// Change the natural frequency, preserving the damping ratio.
    pub fn scaled(mut self, rate: f32) -> Self {
        self.stiffness *= rate * rate;
        self.damping *= rate;
        self
    }

    /// Retuning a running spring only changes its future acceleration.
    pub fn retune(&mut self, model: Self) {
        self.stiffness = model.stiffness;
        self.damping = model.damping;
    }

    /// Expressive shell geometry: a gentle, visible overshoot and soft landing.
    /// Tuned for desktop panel sizes; not an exact Android platform token.
    pub fn spatial(value: f32) -> Self {
        let design = crate::config::design();
        Self::at(
            value,
            design.motion.spatial_stiffness,
            design.motion.spatial_damping,
        )
    }

    /// Short press/squeeze feedback returns faster than a large panel.
    pub fn responsive(value: f32) -> Self {
        let design = crate::config::design();
        Self::at(
            value,
            design.motion.responsive_stiffness,
            design.motion.responsive_damping,
        )
    }

    /// Alpha and color effects should settle without bouncing.
    pub fn effects(value: f32) -> Self {
        let design = crate::config::design();
        Self::at(
            value,
            design.motion.effects_stiffness,
            design.motion.effects_damping,
        )
    }

    pub fn ripple() -> Self {
        // At critical damping the remaining distance is (1 + ωt) exp(−ωt).
        // ωt ≈ 6.638 gives 99% expansion at the configured response time.
        let omega = 6.638 / crate::config::design().motion.ripple_duration;
        Self::at(0.0, omega * omega, 1.0)
    }

    pub(crate) fn velocity(&self) -> f32 {
        self.velocity as f32
    }

    pub fn value(&self) -> f32 {
        self.value as f32
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    /// True once the spring has effectively reached its target.
    pub fn settled(&self) -> bool {
        (self.value - f64::from(self.target)).abs() < 1e-3 && self.velocity.abs() < 1e-3
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Entrance can rebound; dismissal should leave promptly without oscillating.
    /// Retuning changes acceleration, never the current position or velocity.
    pub fn set_panel_target(&mut self, open: bool, stiffness: f32, damping_ratio: f32) {
        self.stiffness = stiffness * if open { 1.0 } else { 1.8 };
        self.damping =
            2.0 * if open {
                damping_ratio
            } else {
                damping_ratio.max(1.0)
            } * self.stiffness.sqrt();
        self.set_target(if open { 1.0 } else { 0.0 });
    }

    /// A fast closing fling can cross zero even with critical damping. Once the
    /// panel leaves the screen, stop it there instead of letting it reappear.
    pub fn step_panel(&mut self, dt: f32) -> bool {
        let active = self.step(dt);
        if self.target == 0.0 && self.value < 0.0 {
            self.finish();
            return false;
        }
        active
    }

    /// Carry measured drag velocity into the released spring (units per second).
    pub fn set_velocity(&mut self, velocity: f32) {
        self.velocity = if velocity.is_finite() {
            f64::from(velocity)
        } else {
            0.0
        };
    }

    /// Set a stable value without simulating intermediate frames. Used when
    /// the user enables Material 3's reduced-motion accessibility preference.
    pub fn snap(&mut self, value: f32) {
        self.value = f64::from(value);
        self.target = value;
        self.velocity = 0.0;
    }

    /// Finish at the configured target, discarding velocity.
    pub fn finish(&mut self) {
        self.snap(self.target);
    }

    /// Analytic damped motion: equal elapsed time produces the same pose at
    /// every refresh rate, including irregular frame intervals.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.value == f64::from(self.target) && self.velocity == 0.0 {
            return false;
        }
        if !dt.is_finite() || dt <= 0.0 {
            return !self.settled();
        }
        // This is an analytic solution, so a long frame does not require a
        // stability clamp. Dropping elapsed time would slow the animation down
        // exactly when the compositor is already missing frames.
        let t = f64::from(dt);
        let x = self.value - f64::from(self.target);
        let v = self.velocity;
        let a = f64::from(self.damping) / 2.0;
        let k = f64::from(self.stiffness);
        let discriminant = a * a - k;
        let (x, v) = if discriminant.abs() < k * 1e-6 {
            let b = v + a * x;
            let decay = (-a * t).exp();
            ((x + b * t) * decay, (v - a * b * t) * decay)
        } else if discriminant < 0.0 {
            let w = (-discriminant).sqrt();
            let (sin, cos) = (w * t).sin_cos();
            let b = (v + a * x) / w;
            let decay = (-a * t).exp();
            (
                decay * (x * cos + b * sin),
                decay * (v * cos - (a * b + w * x) * sin),
            )
        } else {
            let root = discriminant.sqrt();
            let r1 = -a + root;
            let r2 = -a - root;
            let c1 = (v - r2 * x) / (r1 - r2);
            let c2 = x - c1;
            let e1 = (r1 * t).exp();
            let e2 = (r2 * t).exp();
            (c1 * e1 + c2 * e2, r1 * c1 * e1 + r2 * c2 * e2)
        };
        self.value = f64::from(self.target) + x;
        self.velocity = v;
        if self.settled() {
            self.value = f64::from(self.target);
            self.velocity = 0.0;
            return false;
        }
        true
    }
}
