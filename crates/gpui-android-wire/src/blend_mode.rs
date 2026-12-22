use crate::value::wire_enum;

wire_enum! {
	/// How what is drawn, the source, is combined with what is under it, the destination, as
	/// Android's `BlendMode` of the same place in its own order says.
	pub enum BlendMode {
		Clear = 0,
		Source = 1,
		Destination = 2,
		SourceOver = 3,
		DestinationOver = 4,
		SourceIn = 5,
		DestinationIn = 6,
		SourceOut = 7,
		DestinationOut = 8,
		SourceAtop = 9,
		DestinationAtop = 10,
		Xor = 11,
		Plus = 12,
		Modulate = 13,
		Screen = 14,
		Overlay = 15,
		Darken = 16,
		Lighten = 17,
		ColorDodge = 18,
		ColorBurn = 19,
		HardLight = 20,
		SoftLight = 21,
		Difference = 22,
		Exclusion = 23,
		Multiply = 24,
		Hue = 25,
		Saturation = 26,
		Color = 27,
		Luminosity = 28,
	}
}
