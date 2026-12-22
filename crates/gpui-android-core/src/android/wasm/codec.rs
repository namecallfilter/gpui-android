//! How a [`HostEvent`], [`KeyClaims`], fonts, a [`ClipboardItem`] and an image in memory cross
//! between a guest and its host: as bytes, little-endian and unpadded, as a batch does.
//!
//! ```text
//! u8 u32 u64 i64 f32
//! bool        = 0:u8 | 1:u8
//! char        = scalar:u32
//! usize       = u64
//! string      = len:u32 utf8:u8*
//! bytes       = len:u32 u8*
//! option      = 0:u8 | 1:u8 value
//! list        = count:u32 value*
//! array       = value*                  as many as the array holds
//! duration    = secs:u64 nanos:u32
//! struct      = field*                  each field in the order of the tables below
//! enum        = code:u8 field*          the code of the variant in the tables below, and its fields
//! ```

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gpui_android_wire::{
	AttachmentId, BatchSeq, ClickSource, ImageLoad, NodeId, PointerAction, PointerPhase,
	PointerTool, ValueId,
};
use image::{Delay, Frame, RgbaImage};
use thiserror::Error;

use crate::android::{
	AppCallId, CustomAction, DragEnded, DragReleased, Environment, HostCalendar, HostError,
	HostEvent, HostStrings, KeyClaims, KeyId, LayoutDirection, ListScrollState, Pointer,
	PointerButtons, PointerEvent, PointerSample, RangeAction, RequestId, SelectionLayout, Settled,
	SystemPalette, TonalPalette, WindowInsets,
};
use crate::image_location::{ImageData, ImageLocation};
use crate::{
	Bounds, ClipboardEntry, ClipboardItem, ClipboardString, Corners, Edges, Image, ImageFormat,
	KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Pixels, Point, RenderImage, Rgba, SharedString,
	Size, WindowAppearance,
};

/// Encodes `event` as a host writes it into a guest's inbox.
#[must_use]
pub fn encode_event(event: &HostEvent) -> Vec<u8> {
	encode(event)
}

/// Decodes an event that [`encode_event`] encoded.
///
/// # Errors
///
/// Returns an error if `bytes` are not an encoded event, whole.
pub fn decode_event(bytes: &[u8]) -> Result<HostEvent, DecodeError> {
	decode(bytes)
}

/// Encodes `claims` as a guest passes them to `host_claim_keys`.
#[must_use]
pub fn encode_key_claims(claims: &KeyClaims) -> Vec<u8> {
	encode(claims)
}

/// Decodes the claims that [`encode_key_claims`] encoded.
///
/// # Errors
///
/// Returns an error if `bytes` are not encoded claims, whole.
pub fn decode_key_claims(bytes: &[u8]) -> Result<KeyClaims, DecodeError> {
	decode(bytes)
}

/// Encodes `fonts`, each the bytes of a font, as a guest passes them to `host_add_fonts`.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn encode_fonts(fonts: &[Cow<'static, [u8]>]) -> Vec<u8> {
	let mut out = Vec::new();
	write_list(fonts, &mut out);
	out
}

/// Decodes the fonts that a guest passed to `host_add_fonts`.
///
/// # Errors
///
/// Returns an error if `bytes` are not encoded fonts, whole.
pub fn decode_fonts(bytes: &[u8]) -> Result<Vec<Cow<'static, [u8]>>, DecodeError> {
	decode(bytes)
}

/// Encodes `item` as a guest passes it to `host_clipboard_write`, and as a host writes it for
/// `host_clipboard_read`.
#[must_use]
pub fn encode_clipboard_item(item: &ClipboardItem) -> Vec<u8> {
	encode(item)
}

/// Decodes an item that [`encode_clipboard_item`] encoded.
///
/// # Errors
///
/// Returns an error if `bytes` are not an encoded item, whole.
pub fn decode_clipboard_item(bytes: &[u8]) -> Result<ClipboardItem, DecodeError> {
	decode(bytes)
}

/// Encodes `image`, which a guest has in memory, as it passes it to `host_image_hold`.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn encode_image(image: &ImageData) -> Vec<u8> {
	encode(image)
}

/// Holds `image`, which a guest passed to `host_image_hold`, where the host's views read it at
/// `uri`, the URI that the guest gave it.
///
/// # Errors
///
/// Returns an error if `image` is not an encoded image, whole.
pub fn decode_image(uri: &str, image: &[u8]) -> Result<HeldImage, DecodeError> {
	let data: ImageData = decode(image)?;
	Ok(HeldImage {
		_location: ImageLocation::in_memory_at(uri.to_owned().into(), data),
	})
}

/// An image that a guest has in memory, which its host's views read for as long as this is held.
#[derive(Debug)]
pub struct HeldImage {
	_location: ImageLocation,
}

/// Why bytes are not what they were decoded as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DecodeError {
	/// The bytes from `offset` end before a `what` does, or are not one.
	#[error("the bytes from {offset} are not a {what}")]
	Invalid { what: &'static str, offset: usize },
	/// The value ends at `offset`, and bytes follow it.
	#[error("bytes follow the value, from {offset}")]
	Trailing { offset: usize },
}

fn encode(value: &impl Value) -> Vec<u8> {
	let mut out = Vec::new();
	value.write(&mut out);
	out
}

fn decode<T: Value>(bytes: &[u8]) -> Result<T, DecodeError> {
	let mut input = Input { bytes, offset: 0 };
	let value = T::read(&mut input)?;
	if input.offset < bytes.len() {
		return Err(DecodeError::Trailing {
			offset: input.offset,
		});
	}
	Ok(value)
}

/// What crosses as bytes.
trait Value: Sized {
	fn write(&self, out: &mut Vec<u8>);

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError>;
}

/// The bytes that values are read from, and how many of them have been.
struct Input<'bytes> {
	bytes: &'bytes [u8],
	offset: usize,
}

impl<'bytes> Input<'bytes> {
	/// Takes the next `len` bytes, which are of a `what`.
	fn take(&mut self, len: usize, what: &'static str) -> Result<&'bytes [u8], DecodeError> {
		let taken = self.bytes[self.offset..]
			.get(..len)
			.ok_or_else(|| invalid(what, self.offset))?;
		self.offset += len;
		Ok(taken)
	}
}

/// The error of the bytes from `offset`, which are not a `what`.
fn invalid(what: &'static str, offset: usize) -> DecodeError {
	DecodeError::Invalid { what, offset }
}

/// Implements [`Value`] for each number, as its bytes.
macro_rules! numbers {
	($($type:ident),+) => {$(
		impl Value for $type {
			fn write(&self, out: &mut Vec<u8>) {
				out.extend_from_slice(&self.to_le_bytes());
			}

			fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
				let bytes = input.take(size_of::<Self>(), stringify!($type))?;
				Ok(Self::from_le_bytes(bytes.try_into().expect("as many bytes were taken as the number has")))
			}
		}
	)+};
}

numbers!(u8, u32, u64, i32, i64, f32);

/// Implements [`Value`] for each wrapper of one value.
macro_rules! newtypes {
	($($type:ident),+) => {$(
		impl Value for $type {
			fn write(&self, out: &mut Vec<u8>) {
				self.0.write(out);
			}

			fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
				Value::read(input).map(Self)
			}
		}
	)+};
}

newtypes!(
	AppCallId,
	AttachmentId,
	BatchSeq,
	KeyId,
	NodeId,
	Pixels,
	PointerButtons,
	RequestId,
	ValueId
);

/// Implements [`Value`] for each enum of the wire, as its code.
macro_rules! codes {
	($($type:ident),+) => {$(
		impl Value for $type {
			fn write(&self, out: &mut Vec<u8>) {
				out.push(*self as u8);
			}

			fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
				let offset = input.offset;
				let code = u8::read(input)?;
				Self::from_code(code).ok_or_else(|| invalid(stringify!($type), offset))
			}
		}
	)+};
}

codes!(
	ClickSource,
	ImageLoad,
	PointerAction,
	PointerPhase,
	PointerTool
);

/// Implements [`Value`] for a struct, as each of `fields` in turn, which are all of its fields.
macro_rules! record {
	($type:ty { $($field:ident),+ $(,)? }) => {
		impl Value for $type {
			fn write(&self, out: &mut Vec<u8>) {
				let Self { $($field),+ } = self;
				$($field.write(out);)+
			}

			fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
				Ok(Self { $($field: Value::read(input)?),+ })
			}
		}
	};
}

/// Implements [`Value`] for an enum, as the code of its variant and then each of the variant's
/// fields in turn, which are all of them.
macro_rules! variants {
	($type:ident {
		$($code:literal => $variant:ident $(($($item:ident),+))? $({ $($field:ident),+ $(,)? })?,)+
	}) => {
		impl Value for $type {
			fn write(&self, out: &mut Vec<u8>) {
				match self {
					$(Self::$variant $(($($item),+))? $({ $($field),+ })? => {
						out.push($code);
						$($($item.write(out);)+)?
						$($($field.write(out);)+)?
					})+
				}
			}

			fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
				let offset = input.offset;
				Ok(match u8::read(input)? {
					$($code => Self::$variant
						$(($({
							let $item = Value::read(input)?;
							$item
						}),+))?
						$({ $($field: Value::read(input)?),+ })?,
					)+
					_ => return Err(invalid(stringify!($type), offset)),
				})
			}
		}
	};
}

impl Value for bool {
	fn write(&self, out: &mut Vec<u8>) {
		out.push(u8::from(*self));
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		match u8::read(input)? {
			0 => Ok(false),
			1 => Ok(true),
			_ => Err(invalid("bool", offset)),
		}
	}
}

impl Value for char {
	fn write(&self, out: &mut Vec<u8>) {
		u32::from(*self).write(out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		char::from_u32(u32::read(input)?).ok_or_else(|| invalid("char", offset))
	}
}

impl Value for usize {
	fn write(&self, out: &mut Vec<u8>) {
		u64::try_from(*self)
			.expect("a usize has 64 bits at most")
			.write(out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		usize::try_from(u64::read(input)?).map_err(|_| invalid("usize", offset))
	}
}

/// Writes `len`, the length of a string or of a list.
fn write_len(len: usize, out: &mut Vec<u8>) {
	u32::try_from(len)
		.expect("what crosses fits in a guest's memory of 4 GiB")
		.write(out);
}

fn write_bytes(bytes: &[u8], out: &mut Vec<u8>) {
	write_len(bytes.len(), out);
	out.extend_from_slice(bytes);
}

/// Reads the bytes, which [`write_bytes`] wrote, of a `what`.
fn read_bytes<'bytes>(
	input: &mut Input<'bytes>, what: &'static str,
) -> Result<&'bytes [u8], DecodeError> {
	let offset = input.offset;
	let len = usize::try_from(u32::read(input)?).map_err(|_| invalid(what, offset))?;
	input.take(len, what)
}

fn write_list(items: &[impl Value], out: &mut Vec<u8>) {
	write_len(items.len(), out);
	for item in items {
		item.write(out);
	}
}

impl Value for String {
	fn write(&self, out: &mut Vec<u8>) {
		write_bytes(self.as_bytes(), out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		str::from_utf8(read_bytes(input, "string")?)
			.map(str::to_owned)
			.map_err(|_| invalid("string", offset))
	}
}

impl Value for SharedString {
	fn write(&self, out: &mut Vec<u8>) {
		write_bytes(self.as_bytes(), out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		String::read(input).map(Self::from)
	}
}

impl<T: Value> Value for Option<T> {
	fn write(&self, out: &mut Vec<u8>) {
		match self {
			None => out.push(0),
			Some(value) => {
				out.push(1);
				value.write(out);
			}
		}
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		match u8::read(input)? {
			0 => Ok(None),
			1 => T::read(input).map(Some),
			_ => Err(invalid("option", offset)),
		}
	}
}

impl<T: Value> Value for Box<T> {
	fn write(&self, out: &mut Vec<u8>) {
		T::write(self, out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		T::read(input).map(Box::new)
	}
}

impl<T: Value> Value for Vec<T> {
	fn write(&self, out: &mut Vec<u8>) {
		write_list(self, out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let count = u32::read(input)?;
		(0..count).map(|_| T::read(input)).collect()
	}
}

impl<T: Value, const N: usize> Value for [T; N] {
	fn write(&self, out: &mut Vec<u8>) {
		for item in self {
			item.write(out);
		}
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let items: Vec<T> = (0..N).map(|_| T::read(input)).collect::<Result<_, _>>()?;
		Ok(items
			.try_into()
			.ok()
			.expect("as many items were read as the array holds"))
	}
}

impl Value for Duration {
	fn write(&self, out: &mut Vec<u8>) {
		self.as_secs().write(out);
		self.subsec_nanos().write(out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let offset = input.offset;
		let secs = u64::read(input)?;
		let nanos = u32::read(input)?;
		Duration::from_secs(secs)
			.checked_add(Duration::from_nanos(nanos.into()))
			.filter(|_| nanos < 1_000_000_000)
			.ok_or_else(|| invalid("duration", offset))
	}
}

impl Value for Cow<'static, [u8]> {
	fn write(&self, out: &mut Vec<u8>) {
		write_bytes(self, out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		read_bytes(input, "bytes").map(|bytes| Cow::Owned(bytes.to_vec()))
	}
}

/// An encoded image, as its format and its bytes.
impl Value for Arc<Image> {
	fn write(&self, out: &mut Vec<u8>) {
		self.format.write(out);
		write_bytes(&self.bytes, out);
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let format = ImageFormat::read(input)?;
		let bytes = read_bytes(input, "image")?.to_vec();
		Ok(Arc::new(Image::from_bytes(format, bytes)))
	}
}

/// A decoded image, as a list of its frames: each its width, height, delay in milliseconds as a
/// numerator and a denominator, all `u32`, and pixels as bytes.
impl Value for Arc<RenderImage> {
	fn write(&self, out: &mut Vec<u8>) {
		write_len(self.frame_count(), out);
		for index in 0..self.frame_count() {
			let size = self.size(index);
			let (numer, denom) = self.delay(index).numer_denom_ms();
			let header = [
				size.width.0.cast_unsigned(),
				size.height.0.cast_unsigned(),
				numer,
				denom,
			];
			header.write(out);
			let pixels = self
				.as_bytes(index)
				.expect("the image has as many frames as it counts");
			write_bytes(pixels, out);
		}
	}

	fn read(input: &mut Input<'_>) -> Result<Self, DecodeError> {
		let count = u32::read(input)?;
		let frames: Vec<Frame> = (0..count)
			.map(|_| {
				let offset = input.offset;
				let [width, height, numer, denom] = <[u32; 4]>::read(input)?;
				let pixels = read_bytes(input, "frame")?.to_vec();
				let pixels = RgbaImage::from_raw(width, height, pixels)
					.filter(|_| denom != 0)
					.ok_or_else(|| invalid("frame", offset))?;
				let delay = Delay::from_numer_denom_ms(numer, denom);
				Ok(Frame::from_parts(pixels, 0, 0, delay))
			})
			.collect::<Result<_, _>>()?;
		Ok(Arc::new(RenderImage::new(frames)))
	}
}

record!(Range<u32> { start, end });
record!(Size<Pixels> { width, height });
record!(Bounds<Pixels> { origin, size });
record!(Point<Pixels> { x, y });
record!(Point<f32> { x, y });
record!(SelectionLayout { cursor, selection });
record!(Pointer {
	id,
	tool,
	position,
	pressure,
	tilt,
	orientation,
	history,
});
record!(PointerSample {
	time,
	position,
	pressure,
	tilt,
	orientation,
});
record!(PointerEvent {
	action,
	time,
	pointer_id,
	pointers,
	buttons,
	modifiers,
	scroll_delta,
});
record!(CustomAction { index, label });
record!(Edges<Pixels> { top, right, bottom, left });
record!(Corners<Pixels> {
	top_left,
	top_right,
	bottom_right,
	bottom_left,
});
record!(Rgba { r, g, b, a });
record!(TonalPalette { shades });
record!(SystemPalette {
	accent1,
	accent2,
	accent3,
	neutral1,
	neutral2,
	error
});
record!(Modifiers {
	control,
	alt,
	shift,
	platform,
	function
});
record!(Keystroke {
	modifiers,
	key,
	key_char
});
record!(KeyDownEvent { keystroke, is_held });
record!(KeyUpEvent { keystroke });
record!(DragReleased {
	snap,
	target,
	velocity,
	cancelled
});
record!(HostCalendar {
	today,
	first_day_of_week,
	months,
	standalone_months,
	short_months,
	weekdays,
	standalone_weekdays,
	narrow_weekdays,
	short_date_pattern,
	year_month_pattern,
	year_abbr_month_day_pattern,
	year_month_weekday_day_pattern,
	zero_digit,
});
record!(HostStrings {
	bottom_sheet,
	drag_handle,
	dialog,
	alert,
	dismiss,
	navigation_rail,
	navigation_menu,
	tooltip,
	show_tooltip,
	range_start,
	range_end,
	side_sheet,
	menu_expanded,
	menu_collapsed,
	toggle_dropdown_menu,
	search,
	suggestions_available,
	date_picker_title,
	date_picker_headline,
	date_picker_switch_to_year_selection,
	date_picker_switch_to_day_selection,
	date_picker_switch_to_next_month,
	date_picker_switch_to_previous_month,
	date_picker_navigate_to_year_description,
	date_picker_headline_description,
	date_picker_no_selection_description,
	date_picker_today_description,
	date_picker_year_picker_pane_title,
	date_input_title,
	date_input_headline,
	date_input_label,
	date_input_headline_description,
	date_input_no_input_description,
	date_input_invalid_not_allowed,
	date_input_invalid_for_pattern,
	date_input_invalid_year_range,
	date_picker_switch_to_calendar_mode,
	date_picker_switch_to_input_mode,
	am,
	pm,
	select_am_or_pm,
	select_hour,
	select_minutes,
	hour_suffix,
	hour_24h_suffix,
	minute_suffix,
	hour,
	minute,
	hour_text_field,
	minute_text_field,
	hour_error,
	hour_error_24h,
	minute_error,
});
record!(ClipboardItem { entries });
record!(ClipboardString { text, metadata });
record!(WindowInsets {
	status_bars,
	navigation_bars,
	display_cutout,
	system_gestures,
	ime,
	stable,
});
record!(Environment {
	viewport_size,
	scale_factor,
	font_scale,
	animator_duration_scale,
	interactive_ui_timeout,
	non_interactive_ui_timeout,
	touch_exploration_enabled,
	safe_area,
	window_insets,
	display_corner_radii,
	preferred_dialog_width,
	appearance,
	contrast,
	font_weight_adjustment,
	is_24_hour_format,
	system_palette,
	layout_direction,
	locales,
	host_strings,
	host_calendar,
});

variants!(ClipboardEntry {
	0 => String(string),
});
variants!(ImageFormat {
	0 => Png,
	1 => Jpeg,
	2 => Webp,
	3 => Gif,
	4 => Svg,
	5 => Bmp,
	6 => Tiff,
	7 => Ico,
	8 => Pnm,
});
variants!(ImageData {
	0 => Encoded(image),
	1 => Frames(image),
});
variants!(WindowAppearance {
	0 => Light,
	1 => VibrantLight,
	2 => Dark,
	3 => VibrantDark,
});
variants!(LayoutDirection {
	0 => LeftToRight,
	1 => RightToLeft,
});
variants!(ListScrollState {
	0 => Idle,
	1 => Dragging,
	2 => Settling,
});
variants!(RangeAction {
	0 => Set(number),
	1 => Increment,
	2 => Decrement,
});
variants!(Settled {
	0 => Completed(number),
	1 => Interrupted(number),
});
variants!(DragEnded {
	0 => Settled { snap, number },
	1 => Cancelled(number),
});
variants!(HostError {
	0 => NotRegistered(name),
	1 => NoActivity,
	2 => Failed(exception),
	3 => Arguments(reason),
	4 => Value(reason),
	5 => Coded { code, message, details },
});
variants!(KeyClaims {
	0 => All,
	1 => Only(keystrokes),
});
variants!(HostEvent {
	0 => Attached { attachment, window, environment },
	1 => Environment { attachment, environment },
	2 => Detached { attachment },
	3 => Applied { attachment, seq },
	4 => Click { attachment, seq, node, source, x, y, modifiers, click_count },
	5 => LongPress { attachment, seq, node, source, x, y },
	6 => DoubleTap { attachment, seq, node, x, y },
	7 => TextClick { attachment, seq, node, range },
	8 => ListRefresh { attachment, seq, node },
	9 => ListReorder { attachment, seq, node, version, from, to },
	10 => OutsideClick { attachment, seq, node, source, x, y, modifiers },
	11 => RangeAction { attachment, seq, node, action },
	12 => DismissAction { attachment, seq, node },
	13 => Layout { attachment, seq, node, x, y, width, height },
	14 => LayoutInWindow { attachment, seq, node, x, y, width, height },
	15 => Back { attachment, seq, node, gesture, settled },
	16 => Pointer { attachment, seq, node, phase, under, x, y },
	17 => Hover { attachment, seq, node, hovered },
	18 => Scroll { attachment, node, x, y },
	19 => CanvasSize { attachment, node, width, height },
	20 => ImageLoad { attachment, node, source, load, width, height, error },
	21 => ListRange { attachment, node, version, start, end },
	22 => ListScroll { attachment, node, version, first, end, offset, at_start, at_end, following, bounds, rows },
	23 => FocusChanged { attachment, seq, node, elsewhere },
	24 => WindowActive { attachment, active },
	25 => Resumed { attachment },
	26 => Paused { attachment },
	27 => Started { attachment },
	28 => Stopped { attachment },
	29 => Frame { attachment, time },
	30 => KeyDown { attachment, key, event },
	31 => KeyUp { attachment, event },
	32 => RowReleased { attachment, node, row },
	33 => TextChanged { attachment, seq, node, revision, text, selection },
	34 => SelectionChanged { attachment, seq, node, revision, selection },
	35 => Submit { attachment, seq, node, revision, text },
	36 => ValueChanged { attachment, seq, value, number },
	37 => ValueSettled { attachment, value, token, settled },
	38 => DragEnded { attachment, seq, value, ended },
	39 => Reply { request, value },
	40 => StreamItem { request, value },
	41 => StreamEnded { request },
	42 => RequestFailed { request, error },
	43 => MethodCalled { call, name, arguments },
	44 => CallCancelled { call },
	45 => TextLongPress { attachment, seq, node, range },
	46 => DragStarted { attachment, value },
	47 => BytesReply { request, value },
	48 => BytesStreamItem { request, value },
	49 => ReceiveContent { attachment, seq, node, uri, mime_type },
	50 => RawPointer { attachment, seq, node, event },
	51 => CustomAction { attachment, seq, node, action },
	52 => SelectionAction { attachment, seq, node, action, start, end },
	53 => ListScrollState { attachment, seq, node, state },
	54 => DragReleased { attachment, value, released },
	55 => TextLayout {
		attachment, seq, node, width, height, lines, visible_end, truncated, node_width, image_widths
	},
	56 => Drawn { attachment },
	57 => ScrollLayout { attachment, node, bounds, max_offset, children },
	58 => SelectionLayout { attachment, seq, node, layout },
});

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{image_location, point, px};

	fn click() -> HostEvent {
		HostEvent::Click {
			attachment: AttachmentId(1),
			seq: BatchSeq(0x0302),
			node: NodeId(4),
			source: ClickSource::Mouse,
			x: 0.,
			y: 2.,
			modifiers: Modifiers::alt(),
			click_count: 5,
		}
	}

	#[test]
	fn an_event_is_the_code_of_its_variant_and_then_its_fields_in_little_endian() {
		assert_eq!(encode_event(&click()), [
			4, 1, 0, 0, 0, 2, 3, 0, 0, 4, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0x40, 0, 1, 0, 0, 0, 5,
			0, 0, 0
		]);
	}

	fn every_kind_of_environment_field() -> Environment {
		let mut environment = Environment {
			interactive_ui_timeout: Duration::new(3, 5),
			window_insets: WindowInsets {
				status_bars: Edges {
					top: px(24.),
					..Edges::default()
				},
				ime: Edges {
					bottom: px(300.5),
					..Edges::default()
				},
				stable: Edges {
					top: px(24.),
					right: px(0.),
					bottom: px(48.),
					left: px(0.),
				},
				..WindowInsets::default()
			},
			display_corner_radii: Corners {
				top_left: px(16.),
				top_right: px(16.),
				bottom_right: px(20.5),
				bottom_left: px(20.5),
			},
			system_palette: Some(Box::new(SystemPalette::from_argb(
				&(0..78).map(|shade| shade * 0x0001_0203).collect::<Vec<_>>(),
			))),
			layout_direction: LayoutDirection::RightToLeft,
			appearance: WindowAppearance::Dark,
			contrast: -0.5,
			font_weight_adjustment: 300,
			is_24_hour_format: true,
			locales: vec!["ar-EG".into(), "en".into()],
			..Environment::default()
		};
		environment.host_calendar.zero_digit = '٠';
		environment.host_strings.am = "ص".into();
		environment
	}

	#[test]
	fn every_kind_of_field_comes_back_as_it_was_encoded() {
		let attachment = AttachmentId(7);
		let seq = BatchSeq(3);
		let node = NodeId(9);
		let events = [
			HostEvent::Attached {
				attachment,
				window: Some("settings".into()),
				environment: Box::new(every_kind_of_environment_field()),
			},
			HostEvent::KeyDown {
				attachment,
				key: KeyId(2),
				event: KeyDownEvent {
					keystroke: Keystroke::parse("ctrl-shift-a").unwrap(),
					is_held: true,
				},
			},
			HostEvent::Pointer {
				attachment,
				seq,
				node: None,
				phase: PointerPhase::Hover,
				under: vec![node],
				x: -1.5,
				y: f32::MAX,
			},
			HostEvent::TextChanged {
				attachment,
				seq,
				node,
				revision: 4,
				text: "héllo".into(),
				selection: 1..3,
			},
			HostEvent::RangeAction {
				attachment,
				seq,
				node,
				action: RangeAction::Set(0.25),
			},
			HostEvent::ValueSettled {
				attachment,
				value: ValueId(5),
				token: 6,
				settled: Settled::Interrupted(1.),
			},
			HostEvent::DragEnded {
				attachment,
				seq,
				value: ValueId(5),
				ended: DragEnded::Settled {
					snap: Some(2),
					number: 0.5,
				},
			},
			HostEvent::DragStarted {
				attachment,
				value: ValueId(5),
			},
			HostEvent::DragReleased {
				attachment,
				value: ValueId(5),
				released: DragReleased {
					snap: None,
					target: 0.75,
					velocity: -2.5,
					cancelled: true,
				},
			},
			HostEvent::Frame {
				attachment,
				time: Duration::from_nanos(123_456_789_012),
			},
			HostEvent::Drawn { attachment },
			HostEvent::RequestFailed {
				request: RequestId(u64::MAX),
				error: HostError::Failed("java.lang.IllegalStateException".into()),
			},
		];
		for event in events {
			assert_eq!(decode_event(&encode_event(&event)), Ok(event));
		}
	}

	#[test]
	fn a_raw_pointer_comes_back_as_it_was_encoded() {
		let event = HostEvent::RawPointer {
			attachment: AttachmentId(7),
			seq: BatchSeq(3),
			node: NodeId(9),
			event: PointerEvent {
				action: PointerAction::Hover,
				time: Duration::from_nanos(5_000_000_020),
				pointer_id: 1,
				pointers: vec![Pointer {
					id: 1,
					tool: PointerTool::Stylus,
					position: point(px(3.), px(-4.5)),
					pressure: 0.75,
					tilt: 0.5,
					orientation: -1.,
					history: vec![PointerSample {
						time: Duration::from_nanos(5_000_000_010),
						position: point(px(2.), px(-4.)),
						pressure: 0.5,
						tilt: 0.25,
						orientation: -0.5,
					}],
				}],
				buttons: PointerButtons(32),
				modifiers: Modifiers {
					shift: true,
					..Modifiers::default()
				},
				scroll_delta: point(-1., 2.),
			},
		};
		assert_eq!(decode_event(&encode_event(&event)), Ok(event));
	}

	#[test]
	fn a_custom_action_comes_back_as_it_was_encoded() {
		let event = HostEvent::CustomAction {
			attachment: AttachmentId(7),
			seq: BatchSeq(3),
			node: NodeId(9),
			action: CustomAction {
				index: 2,
				label: "Archive".into(),
			},
		};
		assert_eq!(decode_event(&encode_event(&event)), Ok(event));
	}

	#[test]
	fn a_list_scroll_state_comes_back_as_it_was_encoded() {
		for state in [
			ListScrollState::Idle,
			ListScrollState::Dragging,
			ListScrollState::Settling,
		] {
			let event = HostEvent::ListScrollState {
				attachment: AttachmentId(7),
				seq: BatchSeq(3),
				node: NodeId(9),
				state,
			};
			assert_eq!(decode_event(&encode_event(&event)), Ok(event));
		}
	}

	#[test]
	fn coded_failures_and_bytes_come_back_as_they_were_encoded() {
		let events = [
			HostEvent::RequestFailed {
				request: RequestId(2),
				error: HostError::Coded {
					code: "denied".into(),
					message: "the user said no".into(),
					details: Some(r#"{"retry":false}"#.into()),
				},
			},
			HostEvent::BytesReply {
				request: RequestId(3),
				value: vec![0, 1, 0xff],
			},
			HostEvent::BytesStreamItem {
				request: RequestId(4),
				value: Vec::new(),
			},
		];
		for event in events {
			assert_eq!(decode_event(&encode_event(&event)), Ok(event));
		}
	}

	#[test]
	fn claims_of_every_key_or_of_some_come_back_as_they_were_encoded() {
		let some = KeyClaims::Only(vec![
			Keystroke::parse("ctrl-s").unwrap(),
			Keystroke::parse("f5").unwrap(),
		]);
		for claims in [KeyClaims::All, some] {
			assert_eq!(decode_key_claims(&encode_key_claims(&claims)), Ok(claims));
		}
	}

	#[test]
	fn fonts_and_clipboard_items_come_back_as_they_were_encoded() {
		let fonts = vec![Cow::Borrowed(&b"font"[..]), Cow::Owned(vec![0, 1, 2])];
		assert_eq!(decode_fonts(&encode_fonts(&fonts)), Ok(fonts));
		let item = ClipboardItem::new_string_with_metadata("héllo".into(), "{}".into());
		assert_eq!(
			decode_clipboard_item(&encode_clipboard_item(&item)),
			Ok(item)
		);
	}

	#[test]
	fn a_guests_image_is_read_at_its_uri_while_the_host_holds_it() {
		let gif = Image::from_bytes(ImageFormat::Gif, b"gif".to_vec());
		let encoded = encode_image(&ImageData::Encoded(Arc::new(gif)));
		let held = decode_image("gpui-image:encoded/guest", &encoded).unwrap();
		let read = image_location::read_encoded("gpui-image:encoded/guest").unwrap();
		assert_eq!(
			(read.format, read.bytes.as_slice()),
			(ImageFormat::Gif, &b"gif"[..])
		);
		drop(held);
		assert!(image_location::read_encoded("gpui-image:encoded/guest").is_none());

		let pixels = RgbaImage::from_raw(1, 1, vec![1, 2, 3, 4]).unwrap();
		let frame = Frame::from_parts(pixels, 0, 0, Delay::from_numer_denom_ms(250, 1));
		let frames = ImageData::Frames(Arc::new(RenderImage::new(vec![frame])));
		let _held = decode_image("gpui-image:frames/guest", &encode_image(&frames)).unwrap();
		assert_eq!(
			image_location::read_frame("gpui-image:frames/guest", 0),
			Some(vec![1, 1, 250, i32::from_le_bytes([1, 2, 3, 4])])
		);
	}

	#[test]
	fn bytes_that_end_early_have_an_unknown_code_or_go_on_are_not_an_event() {
		let click = encode_event(&click());

		assert_eq!(
			decode_event(&click[..click.len() - 1]),
			Err(DecodeError::Invalid {
				what: "u32",
				offset: 27
			})
		);
		assert_eq!(
			decode_event(&[255]),
			Err(DecodeError::Invalid {
				what: "HostEvent",
				offset: 0
			})
		);
		assert_eq!(
			decode_event(&[click.as_slice(), &[0]].concat()),
			Err(DecodeError::Trailing { offset: 31 })
		);
	}

	#[test]
	fn a_string_that_is_not_utf8_is_not_one() {
		let submit = HostEvent::Submit {
			attachment: AttachmentId(1),
			seq: BatchSeq(1),
			node: NodeId(1),
			revision: 1,
			text: "a".into(),
		};
		let mut bytes = encode_event(&submit);
		*bytes.last_mut().unwrap() = 0xff;

		assert_eq!(
			decode_event(&bytes),
			Err(DecodeError::Invalid {
				what: "string",
				offset: 17
			})
		);
	}
}
