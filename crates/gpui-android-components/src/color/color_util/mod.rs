//! Compose Material 3's color math, of which only what `setLuminance` needs is ported: a color's
//! hue and chroma in CAM16, and the color of a hue, a chroma and an L*.

mod cam;
mod cam_utils;
mod frame;
mod hct_solver;
mod kotlin_math;
#[cfg(test)]
mod tests;

pub(super) use cam::Cam;
pub(super) use cam_utils::argb_from_lstar;
pub(super) use hct_solver::solve_to_int;
