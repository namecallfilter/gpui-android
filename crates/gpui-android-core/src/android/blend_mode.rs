use gpui_android_wire as wire;
use serde::{Deserialize, Serialize};

/// How what is drawn, the source, is combined with what is under it, the destination, as Android's
/// and Compose's `BlendMode` say.
///
/// [`BlendedDrawing::with_blend_mode`](super::BlendedDrawing::with_blend_mode) draws with one in a
/// [`canvas`](crate::canvas). The modes up to [`Xor`](Self::Xor) keep or drop the source and the
/// destination by how opaque the other is, and the others mix their colors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlendMode {
	/// Neither, which clears the destination where the source is drawn.
	Clear,
	/// The source, in place of the destination.
	Source,
	/// The destination, as it is.
	Destination,
	/// The source over the destination.
	#[default]
	SourceOver,
	/// The destination over the source.
	DestinationOver,
	/// The source, only where the destination is.
	SourceIn,
	/// The destination, only where the source is, as a mask keeps it.
	DestinationIn,
	/// The source, only where the destination is not.
	SourceOut,
	/// The destination, only where the source is not: the source cuts a hole.
	DestinationOut,
	/// The source over the destination, only where the destination is.
	SourceAtop,
	/// The destination over the source, only where the source is.
	DestinationAtop,
	/// Each, only where the other is not.
	Xor,
	/// The sum of the two, as light adds up.
	Plus,
	/// The product of the two, and of how opaque they are.
	Modulate,
	/// The inverse of the product of their inverses, which is never darker than either.
	Screen,
	/// `Multiply` where the destination is dark, and `Screen` where it is light.
	Overlay,
	/// The darker of the two, for each of red, green and blue.
	Darken,
	/// The lighter of the two, for each of red, green and blue.
	Lighten,
	/// The destination, brightened by the source.
	ColorDodge,
	/// The destination, darkened by the source.
	ColorBurn,
	/// `Multiply` where the source is dark, and `Screen` where it is light.
	HardLight,
	/// `HardLight`, softer: the destination is darkened or lightened by the source.
	SoftLight,
	/// The difference between the two.
	Difference,
	/// `Difference`, with less contrast.
	Exclusion,
	/// The product of the two, which is never lighter than either. Unlike `Modulate`, it leaves
	/// the destination as it is where the source is transparent.
	Multiply,
	/// The source's hue, at the destination's saturation and luminosity.
	Hue,
	/// The source's saturation, at the destination's hue and luminosity.
	Saturation,
	/// The source's hue and saturation, at the destination's luminosity.
	Color,
	/// The source's luminosity, at the destination's hue and saturation.
	Luminosity,
}

impl BlendMode {
	pub(crate) fn to_wire(self) -> wire::BlendMode {
		match self {
			Self::Clear => wire::BlendMode::Clear,
			Self::Source => wire::BlendMode::Source,
			Self::Destination => wire::BlendMode::Destination,
			Self::SourceOver => wire::BlendMode::SourceOver,
			Self::DestinationOver => wire::BlendMode::DestinationOver,
			Self::SourceIn => wire::BlendMode::SourceIn,
			Self::DestinationIn => wire::BlendMode::DestinationIn,
			Self::SourceOut => wire::BlendMode::SourceOut,
			Self::DestinationOut => wire::BlendMode::DestinationOut,
			Self::SourceAtop => wire::BlendMode::SourceAtop,
			Self::DestinationAtop => wire::BlendMode::DestinationAtop,
			Self::Xor => wire::BlendMode::Xor,
			Self::Plus => wire::BlendMode::Plus,
			Self::Modulate => wire::BlendMode::Modulate,
			Self::Screen => wire::BlendMode::Screen,
			Self::Overlay => wire::BlendMode::Overlay,
			Self::Darken => wire::BlendMode::Darken,
			Self::Lighten => wire::BlendMode::Lighten,
			Self::ColorDodge => wire::BlendMode::ColorDodge,
			Self::ColorBurn => wire::BlendMode::ColorBurn,
			Self::HardLight => wire::BlendMode::HardLight,
			Self::SoftLight => wire::BlendMode::SoftLight,
			Self::Difference => wire::BlendMode::Difference,
			Self::Exclusion => wire::BlendMode::Exclusion,
			Self::Multiply => wire::BlendMode::Multiply,
			Self::Hue => wire::BlendMode::Hue,
			Self::Saturation => wire::BlendMode::Saturation,
			Self::Color => wire::BlendMode::Color,
			Self::Luminosity => wire::BlendMode::Luminosity,
		}
	}
}
