//! Shell motion uses unit-mass damped springs. Each frame advances position and
//! velocity by the elapsed time. Changing a target preserves both quantities.
mod spring;
pub use spring::*;

/// Opacity tied to geometry, with zero slope and acceleration at either end.
/// Clamping keeps a spatial spring's rebound from pulsing the backdrop.
pub fn smooth_opacity(progress: f32) -> f32 {
    // Evaluate in f64 to avoid f32 cancellation near 1 causing tiny reversals.
    let t = f64::from(progress.clamp(0.0, 1.0));
    (t * t * t * (t * (t * 6.0 - 15.0) + 10.0)) as f32
}
#[cfg(test)]
mod tests;
