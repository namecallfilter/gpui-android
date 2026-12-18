//! Kotlin's math on `Float` and `Double` as the JVM does it, which the port follows so that its
//! colors are Compose's to the bit: a function of a `Float` computes in `Double` and rounds the
//! result to a `Float`.

#[expect(
	clippy::cast_possible_truncation,
	reason = "Kotlin's `toFloat`, which rounds to the nearest `Float`"
)]
pub(super) fn narrow(x: f64) -> f32 {
	x as f32
}

pub(super) fn pow(x: f32, y: f32) -> f32 {
	narrow(f64::from(x).powf(f64::from(y)))
}

pub(super) fn sqrt(x: f32) -> f32 {
	narrow(f64::from(x).sqrt())
}

pub(super) fn cos(x: f32) -> f32 {
	narrow(f64::from(x).cos())
}

pub(super) fn atan2(y: f32, x: f32) -> f32 {
	narrow(f64::from(y).atan2(f64::from(x)))
}

/// Kotlin's `sign(Float)`, which is 0 for 0, where Rust's `signum` is 1.
pub(super) fn sign(x: f32) -> f32 {
	if x == 0. { x } else { x.signum() }
}

/// Java's `Math.round(Double)`: the nearest whole number, and the larger of two as near.
#[expect(
	clippy::cast_possible_truncation,
	reason = "the colors the port rounds are channels of 0 to 255, give or take"
)]
pub(super) fn round(x: f64) -> i64 {
	let floor = x.floor();
	let rounded = if x - floor >= 0.5 { floor + 1. } else { floor };
	rounded as i64
}
