//! Polygons with rounded corners, Material's shapes and the morphs between polygons, ported from
//! the `graphics-shapes` library of Android Jetpack and from Compose Material 3.

mod corner;
mod cubic;
mod feature;
mod feature_mapping;
mod float_mapping;
mod material_shape;
mod morph;
mod point;
mod polygon_measure;
mod rounded_polygon;
#[cfg(test)]
mod tests;

pub use corner::CornerRounding;
pub use material_shape::MaterialShape;
pub use morph::Morph;
pub use rounded_polygon::{RoundedPolygon, Rounding};
