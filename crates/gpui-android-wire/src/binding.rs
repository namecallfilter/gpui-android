use std::array;
use std::fmt::{self, Debug, Formatter};
use std::mem::{self, Discriminant};

use crate::batch::ValueId;
use crate::decode_error::{DecodeError, DecodeErrorKind};
use crate::display_list::{DisplayList, DisplayListBuf};
use crate::prop::{Prop, PropId};
use crate::reader::Reader;
use crate::value::{Length, Value, wire_struct};

/// A prop that follows a driven value, as a [`Bind`](crate::PropChange::Bind) entry gives it. A
/// prop that is bound has no other value until it is set or reset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Binding<'text> {
	pub value: ValueId,
	pub mapping: Mapping<'text>,
}

/// What a bound prop is at each number of its value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mapping<'text> {
	/// The value of the stops' prop, linear between the stops and clamped outside them.
	Stops(Stops<'text>),
	/// `Hidden`, which is true while the value is at this number and false otherwise.
	HiddenAt(f32),
	/// The drawings of `DisplayList`.
	Drawings(Drawings<'text>),
	/// The drawings of `DisplayList` at numbers of the bound value and of a second one.
	DrawingGrid(DrawingGrid<'text>),
}

/// A [`Mapping`] as an engine keeps it, which is as it sends it.
#[derive(Debug, Clone, PartialEq)]
pub enum MappingBuf {
	Stops(StopsBuf),
	HiddenAt(f32),
	Drawings(DrawingsBuf),
	DrawingGrid(DrawingGridBuf),
}

/// The stops of a binding: numbers of the value, each above the one before, and the value the
/// prop has at each. There is at least one, and a length's are all in one unit, apart from those
/// that are 0, which is the same in either. No length is auto.
#[derive(Clone, Copy, PartialEq)]
pub struct Stops<'text> {
	prop: PropId,
	count: u32,
	/// Each stop as it is on the wire, one after another.
	encoded: &'text [u8],
}

/// [`Stops`] as an engine keeps them, which is as it sends them.
#[derive(Clone, PartialEq)]
pub struct StopsBuf {
	prop: PropId,
	count: u32,
	/// The number of the last stop.
	last: f32,
	/// The unit of the stops' lengths, once one of them is not 0.
	unit: Option<Discriminant<Length>>,
	encoded: Vec<u8>,
}

/// The drawings of a canvas bound to a value: stops at numbers of the value, at least two, each
/// above the one before, and for each interval between neighboring stops an easing and a display
/// list at each end, every list recorded for one size.
///
/// Within an interval the canvas moves from its first list to its second along its easing when
/// the two match, as [`DisplayList`] says, and shows the first for the first half of the eased
/// interval and the second for the rest when they do not, as CSS animates a property that does
/// not interpolate. Before the first stop it shows the first interval's first list, and after the
/// last stop the last interval's second.
#[derive(Clone, Copy, PartialEq)]
pub struct Drawings<'text> {
	/// How many stops there are.
	count: u32,
	/// The first stop's number, then each interval as it is on the wire.
	encoded: &'text [u8],
}

/// [`Drawings`] as an engine keeps them, which is as it sends them.
#[derive(Clone, PartialEq)]
pub struct DrawingsBuf {
	count: u32,
	/// The number of the last stop.
	last: f32,
	/// The size, in dp, that each list is recorded for.
	width: f32,
	height: f32,
	encoded: Vec<u8>,
}

wire_struct! {
	/// How a canvas's drawing moves over an interval of [`Drawings`], as CSS's `cubic-bezier()`
	/// takes it: a cubic Bézier curve from (0, 0) to (1, 1) of the part of the change made by each
	/// part of the interval. Each x is from 0 to 1.
	Easing {
		x1: f32,
		y1: f32,
		x2: f32,
		y2: f32,
	}
}

/// The drawings of a canvas bound to two values: stops of the bound value, along the grid, and of
/// a second value, across it, at least two of each, each above the one before, with the easing of
/// each interval between neighboring stops, and a display list at each corner of each cell between
/// two neighboring stops along and two across, every list recorded for one size.
///
/// Within a cell the canvas moves between the lists at its corners along each value's easing when
/// the four match, as [`DisplayList`] says, and shows the list at the corner nearest the eased
/// numbers when they do not. Before a value's first stop the canvas is at that stop, and after its
/// last at the last.
#[derive(Clone, Copy, PartialEq)]
pub struct DrawingGrid<'text> {
	/// The second value.
	pub across: ValueId,
	/// The stops along, the stops across and each cell's lists, as they are on the wire.
	encoded: &'text [u8],
}

/// [`DrawingGrid`] as an engine keeps it, which is as it sends it.
#[derive(Clone, PartialEq)]
pub struct DrawingGridBuf {
	across: ValueId,
	encoded: Vec<u8>,
}

/// The stops of one value of a [`DrawingGrid`]: numbers of the value, each above the one before,
/// and the easing of each interval between neighboring stops.
#[derive(Clone, Copy, PartialEq)]
pub struct GridStops<'text> {
	count: u32,
	/// The numbers, and then the easings, as they are on the wire.
	encoded: &'text [u8],
}

/// [`GridStops`] as an engine builds them.
#[derive(Debug, Clone, PartialEq)]
pub struct GridStopsBuf {
	numbers: Vec<f32>,
	easings: Vec<Easing>,
}

/// An interval between two neighboring stops of [`Drawings`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval<'text> {
	pub easing: Easing,
	/// The drawing at the stop the interval starts at.
	pub from: DisplayList<'text>,
	/// The drawing at the stop it ends at.
	pub to: DisplayList<'text>,
	/// The number of the stop it ends at.
	pub end: f32,
}

impl Binding<'_> {
	/// The prop that is bound.
	#[must_use]
	pub fn prop(&self) -> PropId {
		match self.mapping {
			Mapping::Stops(stops) => stops.prop,
			Mapping::HiddenAt(_) => PropId::Hidden,
			Mapping::Drawings(_) | Mapping::DrawingGrid(_) => PropId::DisplayList,
		}
	}

	pub(crate) fn write(&self, out: &mut Vec<u8>) {
		self.value.0.write(out);
		match self.mapping {
			Mapping::Stops(stops) => {
				stops.count.write(out);
				out.extend_from_slice(stops.encoded);
			}
			Mapping::HiddenAt(at) => at.write(out),
			Mapping::Drawings(drawings) => {
				None::<u32>.write(out);
				drawings.count.write(out);
				out.extend_from_slice(drawings.encoded);
			}
			Mapping::DrawingGrid(grid) => {
				Some(grid.across.0).write(out);
				out.extend_from_slice(grid.encoded);
			}
		}
	}
}

impl<'text> Binding<'text> {
	/// Reads the binding of `prop`, or returns `None` if no value can drive that prop.
	pub(crate) fn read(
		prop: PropId, reader: &mut Reader<'text>,
	) -> Result<Option<Self>, DecodeError> {
		if prop != PropId::Hidden && prop != PropId::DisplayList && !takes_stops(prop) {
			return Ok(None);
		}
		let value = ValueId(reader.u32()?);
		let mapping = match prop {
			PropId::Hidden => {
				let offset = reader.position();
				let at = reader.f32()?;
				if !at.is_finite() {
					return Err(malformed(offset, "HiddenAt"));
				}
				Mapping::HiddenAt(at)
			}
			PropId::DisplayList => match Option::<u32>::read(reader)? {
				None => Mapping::Drawings(Drawings::read(reader)?),
				Some(across) => Mapping::DrawingGrid(DrawingGrid::read(ValueId(across), reader)?),
			},
			_ => Mapping::Stops(Stops::read(prop, reader)?),
		};
		Ok(Some(Self { value, mapping }))
	}

	/// Advances `reader` past the mapping payload of a binding for `prop` (after `value` has been
	/// read), returning `Ok(false)` if no value can drive `prop`.
	pub(crate) fn skip_mapping(prop: PropId, reader: &mut Reader<'_>) -> Result<bool, DecodeError> {
		if prop == PropId::Hidden {
			reader.skip(4)?;
			return Ok(true);
		}
		if prop == PropId::DisplayList {
			let offset = reader.position();
			match reader.u8()? {
				0 => Drawings::skip(reader)?,
				1 => {
					reader.skip(4)?;
					DrawingGrid::skip(reader)?;
				}
				code => {
					return Err(DecodeError {
						offset,
						kind: DecodeErrorKind::UnknownCode {
							type_name: "bool",
							code: u16::from(code),
						},
					});
				}
			}
			return Ok(true);
		}
		if !takes_stops(prop) {
			return Ok(false);
		}
		Stops::skip(prop, reader)?;
		Ok(true)
	}
}

impl MappingBuf {
	/// The mapping as a binding takes it.
	#[must_use]
	pub fn as_mapping(&self) -> Mapping<'_> {
		match self {
			Self::Stops(stops) => Mapping::Stops(stops.as_stops()),
			Self::HiddenAt(at) => Mapping::HiddenAt(*at),
			Self::Drawings(drawings) => Mapping::Drawings(drawings.as_drawings()),
			Self::DrawingGrid(grid) => Mapping::DrawingGrid(grid.as_grid()),
		}
	}
}

impl<'text> Stops<'text> {
	/// The prop that the stops give values of.
	#[must_use]
	pub fn prop(&self) -> PropId {
		self.prop
	}

	/// Each stop's number and the value of the prop there, in order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "stops are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn iter(&self) -> impl ExactSizeIterator<Item = (f32, Prop<'text>)> {
		let mut reader = Reader::new(self.encoded);
		let prop = self.prop;
		(0..self.count).map(move |_| {
			let input = reader
				.f32()
				.expect("each stop was checked when it was read or written");
			let output = Prop::read_value(prop, &mut reader)
				.expect("each stop was checked when it was read or written");
			(input, output)
		})
	}

	fn read(prop: PropId, reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let count = reader.u32()?;
		let start = reader.position();
		let mut last = f32::NEG_INFINITY;
		let mut unit = None;
		for _ in 0..count {
			let input = reader.f32()?;
			let output = Prop::read_value(prop, reader)?;
			if !(input.is_finite() && input > last && is_in(&mut unit, output)) {
				return Err(malformed(offset, "Stops"));
			}
			last = input;
		}
		if count == 0 {
			return Err(malformed(offset, "Stops"));
		}
		Ok(Self {
			prop,
			count,
			encoded: reader.since(start),
		})
	}

	fn skip(prop: PropId, reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		if let Some(value_len) = Prop::fixed_value_size(prop) {
			return reader.skip_items(count, 4 + value_len);
		}
		for _ in 0..count {
			reader.skip(4)?;
			Prop::skip_value(prop, reader)?;
		}
		Ok(())
	}
}

impl Debug for Stops<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.iter()).finish()
	}
}

impl StopsBuf {
	/// Stops that start with `output` at the number `input`.
	///
	/// # Panics
	///
	/// Panics if no value can drive the prop of `output` through stops, or `input` is not a finite
	/// number.
	#[must_use]
	pub fn new(input: f32, output: Prop<'_>) -> Self {
		let prop = output.id();
		assert!(takes_stops(prop), "no value drives {prop:?} through stops");
		let mut stops = Self {
			prop,
			count: 0,
			last: f32::NEG_INFINITY,
			unit: None,
			encoded: Vec::new(),
		};
		stops.push(input, output);
		stops
	}

	/// Adds `output` at the number `input`, after the stops there are.
	///
	/// # Panics
	///
	/// Panics if `output` is of another prop than the first stop's, or is auto or a length other
	/// than 0 in another unit than the others, or if `input` is not a finite number above the last
	/// stop's.
	pub fn push(&mut self, input: f32, output: Prop<'_>) {
		assert_eq!(output.id(), self.prop, "every stop is of one prop");
		assert!(
			is_in(&mut self.unit, output),
			"every stop of {:?} is in one unit, and none is auto",
			self.prop
		);
		assert!(
			input.is_finite() && input > self.last,
			"each stop's number is finite and above the one before"
		);
		input.write(&mut self.encoded);
		output.write_value(&mut self.encoded);
		self.last = input;
		self.count += 1;
	}

	/// The stops as a binding takes them.
	#[must_use]
	pub fn as_stops(&self) -> Stops<'_> {
		Stops {
			prop: self.prop,
			count: self.count,
			encoded: &self.encoded,
		}
	}
}

impl Debug for StopsBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.as_stops(), f)
	}
}

impl<'text> Drawings<'text> {
	/// The number of the first stop.
	#[must_use]
	pub fn start(&self) -> f32 {
		self.intervals_after().0
	}

	/// Each interval between neighboring stops, in order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "drawings are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn intervals(&self) -> impl ExactSizeIterator<Item = Interval<'text>> {
		let mut reader = self.intervals_after().1;
		(1..self.count).map(move |_| {
			Interval::read(&mut reader)
				.expect("each interval was checked when it was read or written")
		})
	}

	fn intervals_after(&self) -> (f32, Reader<'text>) {
		let mut reader = Reader::new(self.encoded);
		let start = reader
			.f32()
			.expect("the drawings were checked when they were read or written");
		(start, reader)
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let count = reader.u32()?;
		let start = reader.position();
		let mut last = reader.f32()?;
		let mut size = None;
		let mut ok = count >= 2 && last.is_finite();
		for _ in 1..count {
			let interval = Interval::read(reader)?;
			let (width, height) =
				*size.get_or_insert((interval.from.width(), interval.from.height()));
			ok &= interval.end.is_finite()
				&& interval.end > last
				&& interval.easing.is_curve()
				&& interval.is_for(width, height);
			last = interval.end;
		}
		if !ok {
			return Err(malformed(offset, "Drawings"));
		}
		Ok(Self {
			count,
			encoded: reader.since(start),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let count = reader.u32()?;
		reader.skip(4)?;
		for _ in 1..count {
			Interval::skip(reader)?;
		}
		Ok(())
	}
}

impl Debug for Drawings<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Drawings")
			.field("start", &self.start())
			.field("intervals", &self.intervals().collect::<Vec<_>>())
			.finish()
	}
}

impl DrawingsBuf {
	/// Drawings that start at the number `start` with the interval `first`.
	///
	/// # Panics
	///
	/// Panics if `start` is not a finite number, or `first` is not an interval that can follow
	/// it, as [`push`](Self::push) says.
	#[must_use]
	pub fn new(start: f32, first: Interval<'_>) -> Self {
		assert!(start.is_finite(), "a stop's number is finite");
		let mut drawings = Self {
			count: 1,
			last: start,
			width: first.from.width(),
			height: first.from.height(),
			encoded: Vec::new(),
		};
		start.write(&mut drawings.encoded);
		drawings.push(first);
		drawings
	}

	/// Adds `interval` after the intervals there are.
	///
	/// # Panics
	///
	/// Panics if the number `interval` ends at is not a finite number above the last stop's, if an
	/// x of its easing is not from 0 to 1 or a y is not finite, or if one of its lists is recorded
	/// for another size than the first interval's.
	pub fn push(&mut self, interval: Interval<'_>) {
		assert!(
			interval.end.is_finite() && interval.end > self.last,
			"each stop's number is finite and above the one before"
		);
		assert!(
			interval.easing.is_curve(),
			"each x of an easing is from 0 to 1, and each y is finite"
		);
		assert!(
			interval.is_for(self.width, self.height),
			"every list of a canvas's drawings is recorded for one size"
		);
		interval.write(&mut self.encoded);
		self.last = interval.end;
		self.count += 1;
	}

	/// The drawings as a binding takes them.
	#[must_use]
	pub fn as_drawings(&self) -> Drawings<'_> {
		Drawings {
			count: self.count,
			encoded: &self.encoded,
		}
	}
}

impl Debug for DrawingsBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.as_drawings(), f)
	}
}

impl<'text> DrawingGrid<'text> {
	/// The stops of the bound value.
	#[must_use]
	pub fn along_stops(&self) -> GridStops<'text> {
		self.parts().0
	}

	/// The stops of [`across`](Self::across).
	#[must_use]
	pub fn across_stops(&self) -> GridStops<'text> {
		self.parts().1
	}

	/// The lists at the corners of each cell: at its first stop along and its first across, at its
	/// second along and first across, at its first along and second across, and at its second
	/// along and second across. The cells of the first interval along come first, each across in
	/// order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "a grid is checked when it is read or written, so reading it again cannot fail"
	)]
	pub fn cells(&self) -> impl ExactSizeIterator<Item = [DisplayList<'text>; 4]> {
		let (along, across, mut reader) = self.parts();
		(0..cell_count(along.count, across.count)).map(move |_| {
			array::from_fn(|_| {
				DisplayList::read(&mut reader).expect("each list was checked when it was read")
			})
		})
	}

	fn parts(&self) -> (GridStops<'text>, GridStops<'text>, Reader<'text>) {
		let mut reader = Reader::new(self.encoded);
		let mut stops = || {
			GridStops::read(&mut reader).expect("the grid was checked when it was read or written")
		};
		let along = stops();
		let across = stops();
		(along, across, reader)
	}

	fn read(across: ValueId, reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let offset = reader.position();
		let along = GridStops::read(reader)?;
		let across_stops = GridStops::read(reader)?;
		let mut ok = along.is_valid() && across_stops.is_valid();
		let mut size = None;
		if ok {
			for _ in 0..cell_count(along.count, across_stops.count) * 4 {
				let list = DisplayList::read(reader)?;
				let (width, height) = *size.get_or_insert((list.width(), list.height()));
				ok &= is_for(list, width, height);
			}
		}
		if !ok {
			return Err(malformed(offset, "DrawingGrid"));
		}
		Ok(Self {
			across,
			encoded: reader.since(offset),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		let along = GridStops::skip(reader)?;
		let across = GridStops::skip(reader)?;
		let lists = cell_count(along, across).saturating_mul(4);
		for _ in 0..lists {
			DisplayList::skip(reader)?;
		}
		Ok(())
	}
}

impl Debug for DrawingGrid<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("DrawingGrid")
			.field("across", &self.across)
			.field("along_stops", &self.along_stops())
			.field("across_stops", &self.across_stops())
			.field("cells", &self.cells().collect::<Vec<_>>())
			.finish()
	}
}

impl DrawingGridBuf {
	/// The grid of `along`, the stops of the bound value, and `across_stops`, the stops of
	/// `across`, with the lists at each cell's corners from `cells` in the order that
	/// [`DrawingGrid::cells`] gives them.
	///
	/// # Panics
	///
	/// Panics if `cells` has another number of cells than the stops make, or a list recorded for
	/// another size than the first.
	#[must_use]
	pub fn new(
		across: ValueId, along: &GridStopsBuf, across_stops: &GridStopsBuf,
		cells: impl IntoIterator<Item = [DisplayListBuf; 4]>,
	) -> Self {
		let mut encoded = Vec::new();
		along.write(&mut encoded);
		across_stops.write(&mut encoded);
		let mut count = 0;
		let mut size = None;
		for cell in cells {
			for list in &cell {
				let list = list.as_list();
				let (width, height) = *size.get_or_insert((list.width(), list.height()));
				assert!(
					is_for(list, width, height),
					"every list of a canvas's drawings is recorded for one size"
				);
				list.write(&mut encoded);
			}
			count += 1;
		}
		assert_eq!(
			count,
			cell_count(along.count(), across_stops.count()),
			"a grid has a cell between each two neighboring stops along and each two across"
		);
		Self { across, encoded }
	}

	/// The grid as a binding takes it.
	#[must_use]
	pub fn as_grid(&self) -> DrawingGrid<'_> {
		DrawingGrid {
			across: self.across,
			encoded: &self.encoded,
		}
	}
}

impl Debug for DrawingGridBuf {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(&self.as_grid(), f)
	}
}

impl<'text> GridStops<'text> {
	/// The number of each stop, in order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "stops are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn numbers(&self) -> impl ExactSizeIterator<Item = f32> + use<'text> {
		let mut reader = Reader::new(self.encoded);
		(0..self.count).map(move |_| {
			reader
				.f32()
				.expect("the stops were checked when they were read or written")
		})
	}

	/// The easing of each interval between neighboring stops, in order.
	#[expect(
		clippy::missing_panics_doc,
		reason = "stops are checked when they are read or written, so reading them again cannot fail"
	)]
	pub fn easings(&self) -> impl ExactSizeIterator<Item = Easing> + use<'text> {
		let mut reader = Reader::new(self.encoded);
		reader
			.take_items(self.count, 4)
			.expect("the stops were checked when they were read or written");
		(1..self.count).map(move |_| {
			Easing::read(&mut reader)
				.expect("the stops were checked when they were read or written")
		})
	}

	fn is_valid(&self) -> bool {
		let mut last = f32::NEG_INFINITY;
		let ascending = self.numbers().all(|number| {
			let above = number.is_finite() && number > last;
			last = number;
			above
		});
		self.count >= 2 && ascending && self.easings().all(|easing| easing.is_curve())
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		let count = reader.u32()?;
		let start = reader.position();
		reader.take_items(count, 4)?;
		for _ in 1..count {
			Easing::read(reader)?;
		}
		Ok(Self {
			count,
			encoded: reader.since(start),
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<u32, DecodeError> {
		let count = reader.u32()?;
		reader.skip_items(count, 4)?;
		reader.skip_items(count.saturating_sub(1), 16)?;
		Ok(count)
	}
}

impl Debug for GridStops<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("GridStops")
			.field("numbers", &self.numbers().collect::<Vec<_>>())
			.field("easings", &self.easings().collect::<Vec<_>>())
			.finish()
	}
}

impl GridStopsBuf {
	/// Stops that start at the number `start`.
	///
	/// # Panics
	///
	/// Panics if `start` is not a finite number.
	#[must_use]
	pub fn new(start: f32) -> Self {
		assert!(start.is_finite(), "a stop's number is finite");
		Self {
			numbers: vec![start],
			easings: Vec::new(),
		}
	}

	/// Adds a stop at the number `end` after the last, with `easing` for the interval between them.
	///
	/// # Panics
	///
	/// Panics if `end` is not a finite number above the last stop's, or if an x of `easing` is not
	/// from 0 to 1 or a y is not finite.
	pub fn push(&mut self, easing: Easing, end: f32) {
		let last = *self.numbers.last().expect("stops start with one");
		assert!(
			end.is_finite() && end > last,
			"each stop's number is finite and above the one before"
		);
		assert!(
			easing.is_curve(),
			"each x of an easing is from 0 to 1, and each y is finite"
		);
		self.numbers.push(end);
		self.easings.push(easing);
	}

	fn count(&self) -> u32 {
		u32::try_from(self.numbers.len()).expect("a canvas has fewer stops than a u32 counts")
	}

	fn write(&self, out: &mut Vec<u8>) {
		self.count().write(out);
		for number in &self.numbers {
			number.write(out);
		}
		for easing in &self.easings {
			easing.write(out);
		}
	}
}

fn cell_count(along: u32, across: u32) -> u32 {
	along
		.saturating_sub(1)
		.saturating_mul(across.saturating_sub(1))
}

impl Easing {
	fn is_curve(&self) -> bool {
		(0. ..=1.).contains(&self.x1)
			&& (0. ..=1.).contains(&self.x2)
			&& self.y1.is_finite()
			&& self.y2.is_finite()
	}
}

impl<'text> Value<'text> for Interval<'text> {
	fn write(&self, out: &mut Vec<u8>) {
		self.easing.write(out);
		self.from.write(out);
		self.to.write(out);
		self.end.write(out);
	}

	fn read(reader: &mut Reader<'text>) -> Result<Self, DecodeError> {
		Ok(Self {
			easing: Easing::read(reader)?,
			from: DisplayList::read(reader)?,
			to: DisplayList::read(reader)?,
			end: reader.f32()?,
		})
	}

	fn skip(reader: &mut Reader<'_>) -> Result<(), DecodeError> {
		Easing::skip(reader)?;
		DisplayList::skip(reader)?;
		DisplayList::skip(reader)?;
		reader.skip(4)
	}
}

impl Interval<'_> {
	fn is_for(&self, width: f32, height: f32) -> bool {
		is_for(self.from, width, height) && is_for(self.to, width, height)
	}
}

#[expect(
	clippy::float_cmp,
	reason = "an engine records every list of a canvas's drawings for the one size it gives them"
)]
fn is_for(list: DisplayList<'_>, width: f32, height: f32) -> bool {
	list.width() == width && list.height() == height
}

/// Whether a value can drive `prop` through stops: what a transition can animate.
fn takes_stops(prop: PropId) -> bool {
	matches!(
		prop,
		PropId::Opacity
			| PropId::TranslateX
			| PropId::TranslateY
			| PropId::ScaleX
			| PropId::ScaleY
			| PropId::Rotation
			| PropId::Background
			| PropId::TextColor
			| PropId::BorderColor
			| PropId::TopLeftRadius
			| PropId::TopRightRadius
			| PropId::BottomRightRadius
			| PropId::BottomLeftRadius
			| PropId::Width
			| PropId::Height
			| PropId::PaddingTop
			| PropId::PaddingRight
			| PropId::PaddingBottom
			| PropId::PaddingLeft
			| PropId::MarginTop
			| PropId::MarginRight
			| PropId::MarginBottom
			| PropId::MarginLeft
			| PropId::ColumnGap
			| PropId::RowGap
			| PropId::BorderTopWidth
			| PropId::BorderRightWidth
			| PropId::BorderBottomWidth
			| PropId::BorderLeftWidth
			| PropId::BorderGapStart
			| PropId::BorderGapLength
			| PropId::Elevation
			| PropId::Blur
	)
}

/// Whether `prop`'s value is in `unit`, which a length other than 0 sets if no stop has yet. Auto
/// is in no unit: there is no length between it and another.
fn is_in(unit: &mut Option<Discriminant<Length>>, prop: Prop<'_>) -> bool {
	let length = match prop {
		Prop::Width(length)
		| Prop::Height(length)
		| Prop::MarginTop(length)
		| Prop::MarginRight(length)
		| Prop::MarginBottom(length)
		| Prop::MarginLeft(length) => length,
		Prop::PaddingTop(length)
		| Prop::PaddingRight(length)
		| Prop::PaddingBottom(length)
		| Prop::PaddingLeft(length)
		| Prop::ColumnGap(length)
		| Prop::RowGap(length)
		| Prop::TranslateX(length)
		| Prop::TranslateY(length) => length.into(),
		_ => return true,
	};
	match length {
		Length::Auto => false,
		Length::Dp(0.0) | Length::Fraction(0.0) => true,
		Length::Dp(_) | Length::Fraction(_) => {
			let of_length = mem::discriminant(&length);
			*unit.get_or_insert(of_length) == of_length
		}
	}
}

fn malformed(offset: usize, type_name: &'static str) -> DecodeError {
	DecodeError {
		offset,
		kind: DecodeErrorKind::Malformed { type_name },
	}
}
