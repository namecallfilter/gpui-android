use crate::records::{Records, RecordsBuf};

/// A 4 by 5 matrix, row by row, that each color of a picture is multiplied by, as Android's
/// `ColorMatrix` has it, with its offsets from 0 to 255: 20 numbers, or none to leave the colors as
/// they are.
pub type ColorMatrix<'text> = Records<'text, f32>;

/// [`ColorMatrix`] as an engine keeps it, which is as it sends it.
pub type ColorMatrixBuf = RecordsBuf<f32>;
