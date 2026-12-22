//! Pins the byte format. A change that fails here changes what an already-built host reads, so the
//! next release needs a new `WIRE_VERSION`.

use gpui_android_wire::{
	AccessibilityAction, AlignContent, AlignItems, AnchorAlign, AnimatedProp, AnimatedValuesBuf,
	AttachmentId, Axis, Batch, BatchSeq, BatchWriter, Binding, BlendMode, BoxShadow, BoxShadowsBuf,
	Brush, BrushArea, BrushCircle, BrushGradient, BrushImage, BrushLine, BrushPattern, BrushSweep,
	ClickSource, ClipRect, CollectionInfo, CollectionItemInfo, ColorMatrixBuf, ColorStop,
	ColorStopsBuf, Command, CommandRect, ContentScroll, DecodeError, DecodeErrorKind,
	DefiniteLength, Display, DisplayListBuf, Drag, DragKind, DrawingGridBuf, DrawingsBuf, Easing,
	FillRule, FlexWrap, FrameId, FrameLength, FrameLengthsBuf, FrameQuantity, GridPlacement,
	GridStopsBuf, Header, ImageLayer, ImageLayersBuf, ImageLoad, ImageRect, ImageStack,
	InlineAlignment, InlineImage, Interval, Length, LineCap, LineJoin, LiveRegion, LongPress,
	Mapping, MappingBuf, NodeId, NodeKind, ObjectFit, Op, OutlineBuf, Overflow, PatternShape,
	Pinch, PointerIcon, PointerPhase, Position, Prop, PropChange, PropId, Quad, QuadShadow,
	RadialShape, RadialSize, Repeat, RevealAt, Rgba, Role, RowIndicesBuf, Rows, Segment, Sides,
	SnapPointsBuf, SourceRect, StopOffsets, StopOffsetsBuf, StopsBuf, Stroke, SvgPath,
	SystemBarIcons, TextDecoration, TextLine, TextRange, TextRangesBuf, TextRun, TextRunsBuf,
	TextShadow, TextShadowsBuf, TileMode, Timing, TimingKind, Toggled, Transform, Transition,
	TransitionsBuf, TravelUnit, ValueId, ValueIdsBuf, ValueRange, ValueSource, WIRE_VERSION,
};

const HEADER: Header = Header {
	attachment: AttachmentId(7),
	seq: BatchSeq(0x0102),
};

#[rustfmt::skip]
const HEADER_BYTES: [u8; 12] = [
	25, 0, 0, 0,
	7, 0, 0, 0,
	2, 1, 0, 0,
];

/// A container holding the text "hi", as a first render sends it.
fn hello() -> Vec<u8> {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create(NodeId(0), NodeKind::Container);
	writer.create(NodeId(1), NodeKind::Text);
	writer.set_props(NodeId(0), [
		PropChange::Set(Prop::Display(Display::Flex)),
		PropChange::Set(Prop::Width(Length::Fraction(1.0))),
		PropChange::Set(Prop::Height(Length::Auto)),
		PropChange::Set(Prop::PaddingTop(DefiniteLength::Dp(8.0))),
		PropChange::Set(Prop::Background(Rgba(0x1122_33ff))),
	]);
	writer.set_props(NodeId(1), [
		PropChange::Set(Prop::Text("hi")),
		PropChange::Set(Prop::TextSize(16.0)),
	]);
	writer.set_children(NodeId(0), &[NodeId(1)]);
	writer.set_root(NodeId(0));
	writer.finish()
}

#[rustfmt::skip]
const HELLO_OPS: &[u8] = &[
	// Create 0 Container
	1, 0, 0, 0, 0, 0,
	// Create 1 Text
	1, 1, 0, 0, 0, 1,
	// SetProps 0
	3, 0, 0, 0, 0,
	1, 0, 1,                          // Display = Flex
	4, 0, 2, 0x00, 0x00, 0x80, 0x3f,  // Width = Fraction(1.0)
	5, 0, 0,                          // Height = Auto
	6, 0, 1, 0x00, 0x00, 0x00, 0x41,  // PaddingTop = Dp(8.0)
	10, 0, 0xff, 0x33, 0x22, 0x11,    // Background
	0, 0,
	// SetProps 1
	3, 1, 0, 0, 0,
	11, 0, 2, 0, 0, 0, b'h', b'i',    // Text = "hi"
	13, 0, 0x00, 0x00, 0x80, 0x41,    // TextSize = 16.0
	0, 0,
	// SetChildren 0 [1]
	4, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0,
	// SetRoot 0
	5, 0, 0, 0, 0,
];

fn debug_ops(bytes: &[u8]) -> Vec<String> {
	let batch = Batch::parse(bytes).expect("the test wrote a well-formed batch");
	batch.ops().map(|op| format!("{op:?}")).collect()
}

#[test]
fn first_render_has_the_pinned_bytes() {
	assert_eq!(WIRE_VERSION, 25, "these bytes are version 25");
	let bytes = hello();
	let (header, ops) = bytes.split_at(HEADER_BYTES.len());
	assert_eq!(header, HEADER_BYTES);
	assert_eq!(ops, HELLO_OPS);
}

#[test]
fn first_render_decodes_to_the_ops_that_were_written() {
	let bytes = hello();
	assert_eq!(Batch::parse(&bytes).unwrap().header(), HEADER);
	assert_eq!(debug_ops(&bytes), [
		"Create { node: NodeId(0), kind: Container }",
		"Create { node: NodeId(1), kind: Text }",
		"SetProps { node: NodeId(0), props: [Set(Display(Flex)), Set(Width(Fraction(1.0))), Set(Height(Auto)), \
		 Set(PaddingTop(Dp(8.0))), Set(Background(Rgba(0x112233ff)))] }",
		"SetProps { node: NodeId(1), props: [Set(Text(\"hi\")), Set(TextSize(16.0))] }",
		"SetChildren { node: NodeId(0), children: [NodeId(1)] }",
		"SetRoot { node: NodeId(0) }",
	]);
}

#[test]
fn a_reset_is_the_prop_id_with_the_high_bit_and_no_value() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Reset(PropId::Background),
		PropChange::Set(Prop::FlexGrow(1.0)),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		10, 0x80,
		3, 0, 0x00, 0x00, 0x80, 0x3f,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Reset(Background), Set(FlexGrow(1.0))] }"
	]);
}

#[test]
fn a_bool_is_one_byte() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Clickable(true))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		14, 0, 1,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Clickable(true))] }"
	]);
}

#[test]
fn an_option_is_a_bool_and_then_its_value_if_it_has_one() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Ripple(Some(Rgba(
		0x1122_33ff,
	))))]);
	writer.set_props(NodeId(4), [PropChange::Set(Prop::Ripple(None))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0xf5, 0x01, 1, 0xff, 0x33, 0x22, 0x11,
		0, 0,
		3, 4, 0, 0, 0,
		0xf5, 0x01, 0,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Ripple(Some(Rgba(0x112233ff))))] }",
		"SetProps { node: NodeId(4), props: [Set(Ripple(None))] }",
	]);
}

#[test]
fn a_number_of_lines_is_four_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::LineClamp(Some(0x0102)))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		26, 0, 1, 2, 1, 0, 0,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(LineClamp(Some(258)))] }"
	]);
}

#[test]
fn the_box_and_flex_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::MarginLeft(Length::Auto),
			Prop::RowGap(DefiniteLength::Dp(8.0)),
			Prop::AlignSelf(Some(AlignItems::Baseline)),
			Prop::JustifyContent(Some(AlignContent::SpaceEvenly)),
			Prop::FlexWrap(FlexWrap::WrapReverse),
			Prop::MaxHeight(Length::Fraction(1.0)),
			Prop::AspectRatio(Some(2.0)),
			Prop::Position(Position::Absolute),
			Prop::InsetRight(Length::Dp(-2.0)),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		43, 0, 0,                           // MarginLeft = Auto
		45, 0, 1, 0x00, 0x00, 0x00, 0x41,   // RowGap = Dp(8.0)
		47, 0, 1, 5,                        // AlignSelf = Some(Baseline)
		49, 0, 1, 7,                        // JustifyContent = Some(SpaceEvenly)
		50, 0, 2,                           // FlexWrap = WrapReverse
		55, 0, 2, 0x00, 0x00, 0x80, 0x3f,   // MaxHeight = Fraction(1.0)
		56, 0, 1, 0x00, 0x00, 0x00, 0x40,   // AspectRatio = Some(2.0)
		57, 0, 1,                           // Position = Absolute
		59, 0, 1, 0x00, 0x00, 0x00, 0xc0,   // InsetRight = Dp(-2.0)
		0, 0,
	]);
}

#[test]
fn the_grid_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::Display(Display::Grid),
			Prop::GridColumns(Some(0x0102)),
			Prop::GridRows(None),
			Prop::GridColumnStart(GridPlacement::Line(-2)),
			Prop::GridColumnEnd(GridPlacement::Span(3)),
			Prop::GridRowStart(GridPlacement::Auto),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		1, 0, 3,                // Display = Grid
		100, 0, 1, 2, 1,        // GridColumns = Some(0x0102)
		101, 0, 0,              // GridRows = None
		102, 0, 1, 0xfe, 0xff,  // GridColumnStart = Line(-2)
		103, 0, 2, 3, 0,        // GridColumnEnd = Span(3)
		104, 0, 0,              // GridRowStart = Auto
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Display(Grid)), Set(GridColumns(Some(258))), \
		 Set(GridRows(None)), Set(GridColumnStart(Line(-2))), Set(GridColumnEnd(Span(3))), \
		 Set(GridRowStart(Auto))] }"
	]);
}

#[test]
fn the_list_axis_lanes_staggered_refresh_paged_animated_and_reorderable_props_have_the_pinned_bytes()
 {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::ListAxis(Axis::Horizontal),
			Prop::ListLanes(0x0102),
			Prop::ListStaggered(true),
			Prop::ListRefreshable(true),
			Prop::ListRefreshing(true),
			Prop::ListPaged(true),
			Prop::ListAnimated(true),
			Prop::ListReorderable(true),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x69, 2, 0,     // ListAxis = Horizontal
		0x6a, 2, 2, 1,  // ListLanes = 0x0102
		0x6b, 2, 1,     // ListStaggered = true
		0x6c, 2, 1,     // ListRefreshable = true
		0x6d, 2, 1,     // ListRefreshing = true
		0x6f, 2, 1,     // ListPaged = true
		0x70, 2, 1,     // ListAnimated = true
		0x71, 2, 1,     // ListReorderable = true
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ListAxis(Horizontal)), Set(ListLanes(258)), \
		 Set(ListStaggered(true)), Set(ListRefreshable(true)), Set(ListRefreshing(true)), \
		 Set(ListPaged(true)), Set(ListAnimated(true)), Set(ListReorderable(true))] }"
	]);
}

#[test]
fn the_list_lane_gap_and_content_padding_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::ListLaneGap(10.),
			Prop::ListContentPaddingStart(16.),
			Prop::ListContentPaddingEnd(12.),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x7c, 2, 0, 0, 0x20, 0x41, // ListLaneGap = 10
		0x7d, 2, 0, 0, 0x80, 0x41, // ListContentPaddingStart = 16
		0x7e, 2, 0, 0, 0x40, 0x41, // ListContentPaddingEnd = 12
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ListLaneGap(10.0)), \
		 Set(ListContentPaddingStart(16.0)), Set(ListContentPaddingEnd(12.0))] }"
	]);
}

#[test]
fn the_list_refresh_offset_and_colors_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::ListRefreshOffset(48.),
			Prop::ListRefreshColor(Some(Rgba(0x1122_33ff))),
			Prop::ListRefreshContainerColor(None),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x74, 2, 0, 0, 0x40, 0x42,           // ListRefreshOffset = 48
		0x75, 2, 1, 0xff, 0x33, 0x22, 0x11,  // ListRefreshColor = Some(0x112233ff)
		0x76, 2, 0,                          // ListRefreshContainerColor = None
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ListRefreshOffset(48.0)), \
		 Set(ListRefreshColor(Some(Rgba(0x112233ff)))), Set(ListRefreshContainerColor(None))] }"
	]);
}

#[test]
fn the_sticky_headers_prop_is_its_code_the_number_of_rows_and_each_row() {
	let mut headers = RowIndicesBuf::default();
	for row in [0, 0x0102] {
		headers.push(&row);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	let headers = Prop::ListStickyHeaders(headers.as_records());
	writer.set_props(NodeId(3), [PropChange::Set(headers)]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x6e, 2, 2, 0, 0, 0, 0, 0, 0, 0, 2, 1, 0, 0,  // ListStickyHeaders = [0, 0x0102]
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ListStickyHeaders([0, 258]))] }"
	]);
}

#[test]
fn the_reorderable_rows_prop_is_its_code_the_number_of_rows_and_each_row() {
	let mut runs = RowIndicesBuf::default();
	for row in [1, 0x0102] {
		runs.push(&row);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	let runs = Prop::ListReorderableRows(runs.as_records());
	writer.set_props(NodeId(3), [PropChange::Set(runs)]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x77, 2, 2, 0, 0, 0, 1, 0, 0, 0, 2, 1, 0, 0,  // ListReorderableRows = [1, 0x0102]
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ListReorderableRows([1, 258]))] }"
	]);
}

#[test]
fn the_scroll_snap_offsets_prop_is_its_code_the_number_of_offsets_and_each_offset() {
	let mut offsets = SnapPointsBuf::default();
	for offset in [0., 96.5] {
		offsets.push(&offset);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	let offsets = Prop::ScrollSnapOffsets(offsets.as_records());
	writer.set_props(NodeId(3), [PropChange::Set(offsets)]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x72, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xc1, 0x42,  // ScrollSnapOffsets = [0, 96.5]
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ScrollSnapOffsets([0.0, 96.5]))] }"
	]);
}

#[test]
fn the_border_corner_opacity_and_hidden_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::BorderTopWidth(1.0),
			Prop::BorderLeftWidth(2.0),
			Prop::BorderColor(Rgba(0x1122_33ff)),
			Prop::Opacity(0.5),
			Prop::Hidden(true),
			Prop::TopLeftRadius(4.0),
			Prop::BottomLeftRadius(8.0),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		62, 0, 0x00, 0x00, 0x80, 0x3f,      // BorderTopWidth = 1.0
		65, 0, 0x00, 0x00, 0x00, 0x40,      // BorderLeftWidth = 2.0
		66, 0, 0xff, 0x33, 0x22, 0x11,      // BorderColor
		67, 0, 0x00, 0x00, 0x00, 0x3f,      // Opacity = 0.5
		69, 0, 1,                           // Hidden = true
		200, 0, 0x00, 0x00, 0x80, 0x40,     // TopLeftRadius = 4.0
		203, 0, 0x00, 0x00, 0x00, 0x41,     // BottomLeftRadius = 8.0
		0, 0,
	]);
}

#[test]
fn the_shadows_of_a_box_are_their_number_and_then_each_shadow_field_by_field() {
	let written = [
		BoxShadow {
			color: Rgba(0x1122_33ff),
			offset_x: 1.0,
			offset_y: 2.0,
			blur: 4.0,
			spread: -1.0,
		},
		BoxShadow {
			color: Rgba(0x0000_0080),
			offset_x: 0.0,
			offset_y: 0.5,
			blur: 0.0,
			spread: 8.0,
		},
	];
	let mut shadows = BoxShadowsBuf::default();
	for shadow in &written {
		shadows.push(shadow);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::BoxShadows(
		shadows.as_records(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		68, 0, 2, 0, 0, 0,
		0xff, 0x33, 0x22, 0x11,             // color
		0x00, 0x00, 0x80, 0x3f,             // 1.0 right
		0x00, 0x00, 0x00, 0x40,             // 2.0 down
		0x00, 0x00, 0x80, 0x40,             // blurred by 4.0
		0x00, 0x00, 0x80, 0xbf,             // spread by -1.0
		0x80, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x3f,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x41,
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets the shadows of a box");
	};
	let Some(PropChange::Set(Prop::BoxShadows(read))) = props.next() else {
		panic!("the op sets the shadows");
	};
	assert_eq!(read, shadows.as_records());
	assert_eq!(read.iter().collect::<Vec<_>>(), written);
}

#[test]
fn the_offsets_of_a_gradients_stops_are_in_front_of_its_kind_and_as_many_as_the_stops() {
	let stops = color_stops(&[(0., 0x1122_33ff), (1., 0x4455_66ff)]);
	let offsets = |all: &[f32]| {
		let mut offsets = StopOffsetsBuf::default();
		for offset in all {
			offsets.push(offset);
		}
		offsets
	};
	let mask = |offsets: &StopOffsetsBuf| {
		let gradient = BrushGradient {
			tile: TileMode::Clamp,
			stops: stops.as_records(),
			offsets: offsets.as_records(),
			area: None,
		};
		let mask = Prop::MaskBrush(Some(Brush::Linear {
			angle: 180.,
			gradient,
		}));
		let mut writer = BatchWriter::new(Vec::new(), HEADER);
		writer.set_props(NodeId(3), [PropChange::Set(mask)]);
		writer.finish()
	};
	let bytes = mask(&offsets(&[24., -24.]));
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x0c, 0x03, 1,                      // a mask
		6, 2, 0, 0, 0,                      // the offsets of two stops
		0x00, 0x00, 0xc0, 0x41,             // 24.0
		0x00, 0x00, 0xc0, 0xc1,             // -24.0
		1, 0x00, 0x00, 0x34, 0x43,          // a linear gradient at 180.0
		1, 2, 0, 0, 0,                      // clamped, of two stops
		0x00, 0x00, 0x00, 0x00, 0xff, 0x33, 0x22, 0x11,
		0x00, 0x00, 0x80, 0x3f, 0xff, 0x66, 0x55, 0x44,
		0, 0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { props, .. }) = batch.ops().next() else {
		panic!("the batch sets props");
	};
	let read = props.collect::<Vec<_>>();
	let [PropChange::Set(Prop::MaskBrush(Some(Brush::Linear { gradient, .. })))] = read.as_slice()
	else {
		panic!("the batch sets a linear mask");
	};
	assert_eq!(gradient.offsets.iter().collect::<Vec<_>>(), [24., -24.]);

	let error = Batch::parse(&mask(&offsets(&[24.]))).expect_err("one of two stops has an offset");
	assert_eq!(error.kind, DecodeErrorKind::Malformed {
		type_name: "Brush"
	});
}

#[test]
fn a_layer_and_how_it_is_drawn_have_the_pinned_bytes() {
	let matrix = ColorMatrixBuf::new(&[2.; 20]);
	let props = [
		Prop::Layer(true),
		Prop::BlendMode(BlendMode::Multiply),
		Prop::ColorMatrix(matrix.as_matrix()),
	];
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), props.map(PropChange::Set));
	let bytes = writer.finish();
	#[rustfmt::skip]
	let start = [
		3, 3, 0, 0, 0,
		0x0d, 0x03, 1,                      // a layer
		0x0e, 0x03, 24,                     // multiplied
		0x0f, 0x03, 20, 0, 0, 0,            // the 20 numbers of a color matrix
	];
	let two = [0x00, 0x00, 0x00, 0x40];
	assert_eq!(
		bytes[HEADER_BYTES.len()..],
		[&start[..], &two.repeat(20), &[0, 0]].concat()
	);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { props: read, .. }) = batch.ops().next() else {
		panic!("the batch sets props");
	};
	assert_eq!(read.collect::<Vec<_>>(), props.map(PropChange::Set));
}

#[test]
fn a_pointer_icon_and_the_room_for_a_scroll_bar_have_the_pinned_bytes() {
	let props = [
		Prop::OverflowY(Overflow::Scroll),
		Prop::ScrollbarWidth(2.),
		Prop::PointerIcon(Some(PointerIcon::Grabbing)),
	];
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), props.map(PropChange::Set));
	#[rustfmt::skip]
	let expected = [
		3, 3, 0, 0, 0,
		216, 0, 3,                          // scrolls up and down
		0x14, 0x03, 0x00, 0x00, 0x00, 0x40, // past a bar 2 dp wide
		0x13, 0x03, 1, 21,                  // the icon 21 after the arrow
		0, 0,
	];
	assert_eq!(writer.finish()[HEADER_BYTES.len()..], expected);
}

#[test]
fn what_is_drawn_around_a_node_has_the_pinned_bytes() {
	let mut behind = DisplayListBuf::new(40., 30.);
	let mut list = DisplayListBuf::new(40., 30.);
	behind.content();
	list.blend(BlendMode::Multiply);
	assert!(list.is_blending());
	list.append(&behind);
	list.layer(1., None);
	assert!(!list.is_blending());
	list.end();
	list.end();
	assert!(!list.is_blending());
	let drawings = [Some(list.as_list()), None];
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	for drawing in drawings {
		let drawing = Prop::ContentDrawing(drawing);
		writer.set_props(NodeId(3), [PropChange::Set(drawing)]);
	}
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x10, 0x03, 1,                      // a drawing around the node
		0x00, 0x00, 0x20, 0x42,             // 40.0 wide
		0x00, 0x00, 0xf0, 0x41,             // 30.0 high
		5, 0, 0, 0, 14, 0, 0, 0,            // five commands in 14 bytes
		11, 24,                             // multiplied
		12,                                 // the node
		9, 0x00, 0x00, 0x80, 0x3f, 0, 0, 0, 0, // a layer
		4, 4,
		0, 0,
		3, 3, 0, 0, 0,
		0x10, 0x03, 0,                      // none
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let read = batch.ops().flat_map(|op| match op {
		Op::SetProps { props, .. } => props.collect::<Vec<_>>(),
		op => panic!("the batch only sets props, not {op:?}"),
	});
	let sent = drawings.map(|drawing| PropChange::Set(Prop::ContentDrawing(drawing)));
	assert_eq!(read.collect::<Vec<_>>(), sent);
}

#[test]
fn the_brushes_of_a_box_its_clip_shape_and_its_blur_have_the_pinned_bytes() {
	let stops = color_stops(&[(0.25, 0x1122_33ff), (0.75, 0x4455_6680)]);
	let background = Brush::Linear {
		angle: 2.,
		gradient: BrushGradient {
			tile: TileMode::Clamp,
			stops: stops.as_records(),
			offsets: StopOffsets::NONE,
			area: None,
		},
	};
	let border = Brush::Image {
		image: BrushImage {
			fit: ObjectFit::Cover,
			tile: TileMode::Clamp,
			opacity: 0.5,
		},
		source: "a",
		area: None,
	};
	let shape = OutlineBuf::new(10., 4., FillRule::NonZero, &[
		Segment::MoveTo { x: 1., y: 2. },
		Segment::Close,
	]);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	let props = [
		Prop::BackgroundBrush(Some(background)),
		Prop::BorderBrush(Some(border)),
		Prop::ClipShape(Some(shape.as_outline())),
		Prop::Blur(4.),
	];
	writer.set_props(NodeId(3), props.map(PropChange::Set));
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0xbd, 0x02, 1,
		1,                                  // linear
		0x00, 0x00, 0x00, 0x40,             // at 2.0 degrees
		1,                                  // held past its ends
		2, 0, 0, 0,                         // two stops
		0x00, 0x00, 0x80, 0x3e,             // from 0.25
		0xff, 0x33, 0x22, 0x11,
		0x00, 0x00, 0x40, 0x3f,             // to 0.75
		0x80, 0x66, 0x55, 0x44,
		0,                                  // over the node's box
		0xbe, 0x02, 1,
		3,                                  // an image
		2, 1,                               // that covers the box, held past its edges
		0x00, 0x00, 0x00, 0x3f,             // at half its opacity
		1, 0, 0, 0, b'a',
		0,                                  // over the node's box
		231, 0, 1,
		0x00, 0x00, 0x20, 0x41,             // 10.0 wide
		0x00, 0x00, 0x80, 0x40,             // 4.0 high
		1,                                  // nonzero
		2, 0, 0, 0,                         // two segments
		0, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x40, // move to 1, 2
		4,                                  // close
		232, 0, 0x00, 0x00, 0x80, 0x40,     // blurred by 4.0
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { props: read, .. }) = batch.ops().next() else {
		panic!("the batch sets the three props");
	};
	assert_eq!(read.collect::<Vec<_>>(), props.map(PropChange::Set));
}

#[test]
fn a_tracked_frame_is_its_id_and_each_frame_length_is_its_prop_frame_quantity_scale_and_offset() {
	let length = FrameLength {
		prop: PropId::BorderGapLength,
		frame: FrameId(7),
		quantity: FrameQuantity::Width,
		scale: 0.75,
		offset: 8.0,
	};
	let mut lengths = FrameLengthsBuf::default();
	lengths.push(&length);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Set(Prop::TrackedFrame(Some(FrameId(7)))),
		PropChange::Set(Prop::FrameLengths(lengths.as_records())),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x66, 0x02, 1, 7, 0, 0, 0,
		0x67, 0x02, 1, 0, 0, 0,
		0xdf, 0x00,                         // the gap's length
		7, 0, 0, 0,                         // follows frame 7
		1,                                  // its width
		0x00, 0x00, 0x40, 0x3f,             // times 0.75
		0x00, 0x00, 0x00, 0x41,             // plus 8.0
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { props, .. }) = batch.ops().next() else {
		panic!("the batch sets the frame props");
	};
	let read: Vec<_> = props.collect();
	assert_eq!(
		read[0],
		PropChange::Set(Prop::TrackedFrame(Some(FrameId(7))))
	);
	let PropChange::Set(Prop::FrameLengths(read)) = read[1] else {
		panic!("the op sets the frame lengths");
	};
	assert_eq!(read.iter().collect::<Vec<_>>(), [length]);
}

#[test]
fn shadows_cut_short_are_rejected() {
	// Two shadows are promised, and the batch ends in the first, after its color.
	let ops = [3, 0, 0, 0, 0, 68, 0, 2, 0, 0, 0, 1, 2, 3, 4];
	assert_eq!(parse_error(HEADER_BYTES, &ops), DecodeError {
		offset: 12 + ops.len(),
		kind: DecodeErrorKind::Truncated,
	});
}

#[test]
fn a_display_list_is_its_size_its_number_of_commands_their_length_and_each_command() {
	let mut list = DisplayListBuf::new(100., 50.);
	list.clip(&ClipRect {
		x: 0.,
		y: 0.,
		width: 10.,
		height: 10.,
	});
	list.fill(FillRule::EvenOdd, Brush::Solid(Rgba(0xff00_00ff)), &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 10., y: 0. },
		Segment::Close,
	]);
	list.end();
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::DisplayList(
		list.as_list(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x62, 0x02,
		0x00, 0x00, 0xc8, 0x42,             // 100.0 wide
		0x00, 0x00, 0x48, 0x42,             // 50.0 high
		3, 0, 0, 0,                         // three commands
		48, 0, 0, 0,                        // in 48 bytes
		2,                                  // clip
		0, 0, 0, 0, 0, 0, 0, 0,
		0x00, 0x00, 0x20, 0x41,
		0x00, 0x00, 0x20, 0x41,
		0,                                  // fill
		0,                                  // even-odd
		0, 0xff, 0x00, 0x00, 0xff,          // in solid red
		3, 0, 0, 0,                         // three segments
		0, 0, 0, 0, 0, 0, 0, 0, 0,          // move to 0, 0
		1, 0x00, 0x00, 0x20, 0x41, 0, 0, 0, 0, // line to 10, 0
		4,                                  // close
		4,                                  // end
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets a display list");
	};
	let Some(PropChange::Set(Prop::DisplayList(read))) = props.next() else {
		panic!("the op sets the display list");
	};
	assert_eq!(read, list.as_list());
}

/// The stops of a gradient, each a fraction along it and a color.
fn color_stops(stops: &[(f32, u32)]) -> ColorStopsBuf {
	let mut buf = ColorStopsBuf::default();
	for &(at, color) in stops {
		buf.push(&ColorStop {
			at,
			color: Rgba(color),
		});
	}
	buf
}

/// The area of a brush in the tests of a display list's brushes.
const AREA: BrushArea = BrushArea {
	x: 1.,
	y: 2.,
	width: 3.,
	height: 4.,
};

const QUAD: Quad = Quad {
	x: 1.,
	y: 2.,
	width: 3.,
	height: 4.,
	top_left_radius: 5.,
	top_right_radius: 6.,
	bottom_right_radius: 7.,
	bottom_left_radius: 8.,
	background: Rgba(0x7788_99ff),
	border_top_width: 9.,
	border_right_width: 10.,
	border_bottom_width: 11.,
	border_left_width: 12.,
	border_color: Rgba(0xaabb_ccff),
};

#[test]
fn each_number_and_color_of_a_command_is_read_back() {
	let stroke = Stroke {
		width: 2.,
		cap: LineCap::Round,
		join: LineJoin::Bevel,
		miter_limit: 4.,
		trim_start: 0.25,
		trim_end: 0.75,
		dash_phase: 1.5,
	};
	let stops = color_stops(&[(0., 0x1122_33ff), (0.5, 0x4455_66ff), (1., 0x7788_99ff)]);
	let gradient = Brush::Linear {
		angle: 30.,
		gradient: BrushGradient {
			tile: TileMode::Repeat,
			stops: stops.as_records(),
			offsets: StopOffsets::NONE,
			area: Some(AREA),
		},
	};
	let transform = Transform {
		translate_x: 5.,
		translate_y: 6.,
		rotation: 45.,
		scale_x: 2.,
		scale_y: 0.5,
		origin_x: 7.,
		origin_y: 8.,
	};
	let segments = [
		Segment::MoveTo { x: 1., y: 1. },
		Segment::QuadTo {
			control_x: 2.,
			control_y: 3.,
			x: 4.,
			y: 5.,
		},
		Segment::CubicTo {
			control_a_x: 6.,
			control_a_y: 7.,
			control_b_x: 8.,
			control_b_y: 9.,
			x: 10.,
			y: 11.,
		},
	];
	let mut list = DisplayListBuf::new(20., 30.);
	list.transform(&transform);
	list.stroke(&stroke, &[3., 1.], gradient, &segments);
	list.end();
	list.quad(&QUAD);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(0), [PropChange::Set(Prop::DisplayList(
		list.as_list(),
	))]);
	let bytes = writer.finish();
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets a display list");
	};
	let Some(PropChange::Set(Prop::DisplayList(read))) = props.next() else {
		panic!("the op sets the display list");
	};
	assert_eq!((read.width(), read.height()), (20., 30.));
	let commands: Vec<Command<'_>> = read.commands().collect();
	let [
		Command::Transform(read_transform),
		Command::Stroke {
			stroke: read_stroke,
			dashes,
			brush,
			segments: read_segments,
		},
		Command::End,
		Command::Quad(read_quad),
	] = commands.as_slice()
	else {
		panic!("the list is a stroke in a transform and a quad, and not {commands:?}");
	};
	assert_eq!(*read_transform, transform);
	assert_eq!(*read_stroke, stroke);
	assert_eq!(dashes.iter().collect::<Vec<_>>(), [3., 1.]);
	assert_eq!(*brush, gradient);
	assert_eq!(read_segments.iter().collect::<Vec<_>>(), segments);
	assert_eq!(*read_quad, QUAD);
}

#[test]
fn an_image_a_gradient_between_two_points_a_sweep_and_a_pattern_are_each_read_back_as_written() {
	let stops = color_stops(&[(0., 0x1122_33ff), (0.5, 0x4455_66ff)]);
	let gradient = BrushGradient {
		tile: TileMode::Decal,
		stops: stops.as_records(),
		offsets: StopOffsets::NONE,
		area: Some(AREA),
	};
	let brushes = [
		Brush::Image {
			image: BrushImage {
				fit: ObjectFit::None,
				tile: TileMode::Mirror,
				opacity: 0.5,
			},
			source: "hatch",
			area: Some(AREA),
		},
		Brush::LinearBetween {
			line: BrushLine {
				start_x: 0.25,
				start_y: 0.5,
				end_x: 1.5,
				end_y: -2.,
			},
			gradient,
		},
		Brush::Sweep {
			sweep: BrushSweep {
				center_x: 0.5,
				center_y: 0.25,
				start_angle: 45.,
			},
			gradient,
		},
		Brush::Pattern {
			pattern: BrushPattern {
				shape: PatternShape::Slash,
				color: Rgba(0x1122_3380),
				size: 1.5,
				gap: 2.5,
			},
			area: Some(AREA),
		},
	];
	for brush in brushes {
		let mut list = DisplayListBuf::new(20., 30.);
		list.fill(FillRule::EvenOdd, brush, &[Segment::MoveTo {
			x: 1.,
			y: 1.,
		}]);
		let read = list.as_list();
		let commands: Vec<Command<'_>> = read.commands().collect();
		let [Command::Fill { brush: read, .. }] = commands.as_slice() else {
			panic!("the list is a fill, and not {commands:?}");
		};
		assert_eq!(*read, brush);
	}
}

#[test]
fn a_quad_with_a_brush_and_dashes_is_read_back_as_written() {
	let brush = Brush::Pattern {
		pattern: BrushPattern {
			shape: PatternShape::Checkerboard,
			color: Rgba(0x1122_33ff),
			size: 4.,
			gap: 0.,
		},
		area: Some(AREA),
	};
	let mut list = DisplayListBuf::new(20., 30.);
	list.styled_quad(brush, /* dashed= */ true, &QUAD);
	let read = list.as_list();
	let commands: Vec<Command<'_>> = read.commands().collect();
	assert_eq!(commands, [Command::StyledQuad {
		dashed: true,
		brush,
		quad: QUAD,
	}]);
}

#[test]
fn a_shadow_and_an_inset_shadow_are_read_back_as_written() {
	let shadow = QuadShadow {
		x: 1.,
		y: 2.,
		width: 3.,
		height: 4.,
		top_left_radius: 5.,
		top_right_radius: 6.,
		bottom_right_radius: 7.,
		bottom_left_radius: 8.,
		color: Rgba(0x7788_99ff),
		offset_x: 9.,
		offset_y: 10.,
		blur: 11.,
		spread: 12.,
	};
	let mut list = DisplayListBuf::new(20., 30.);
	list.drop_shadow(&shadow);
	list.inset_shadow(&shadow);
	let read = list.as_list();
	let commands: Vec<Command<'_>> = read.commands().collect();
	assert_eq!(commands, [
		Command::DropShadow(shadow),
		Command::InsetShadow(shadow)
	]);
}

#[test]
fn a_line_of_text_and_an_image_are_each_its_struct_and_then_its_strings() {
	let line = TextLine {
		x: 1.,
		y: 2.,
		anchor: 0.5,
		size: 12.,
		weight: 700.,
		letter_spacing: 0.,
		color: Rgba(0x0000_00ff),
		italic: true,
		underline: false,
		strikethrough: true,
	};
	let rect = ImageRect {
		x: 0.,
		y: 0.,
		width: 4.,
		height: 4.,
		top_left_radius: 1.,
		top_right_radius: 0.,
		bottom_right_radius: 0.,
		bottom_left_radius: 0.,
		fit: ObjectFit::Cover,
		grayscale: true,
	};
	let mut list = DisplayListBuf::new(10., 10.);
	list.text(&line, "a", "Hi");
	list.image(&rect, "b");
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::DisplayList(
		list.as_list(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x62, 0x02,
		0x00, 0x00, 0x20, 0x41,             // 10.0 wide
		0x00, 0x00, 0x20, 0x41,             // 10.0 high
		2, 0, 0, 0,                         // two commands
		83, 0, 0, 0,                        // in 83 bytes
		6,                                  // text
		0x00, 0x00, 0x80, 0x3f,             // at x 1.0
		0x00, 0x00, 0x00, 0x40,             // and y 2.0
		0x00, 0x00, 0x00, 0x3f,             // half of it left of x
		0x00, 0x00, 0x40, 0x41,             // 12.0 sp
		0x00, 0x00, 0x2f, 0x44,             // weight 700
		0, 0, 0, 0,                         // no letter spacing
		0xff, 0x00, 0x00, 0x00,             // black, 0x000000ff
		1, 0, 1,                            // italic, struck through
		1, 0, 0, 0, b'a',                   // in the family "a"
		2, 0, 0, 0, b'H', b'i',             // "Hi"
		7,                                  // image
		0, 0, 0, 0, 0, 0, 0, 0,
		0x00, 0x00, 0x80, 0x40,
		0x00, 0x00, 0x80, 0x40,
		0x00, 0x00, 0x80, 0x3f,             // a round top left corner
		0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
		2,                                  // covered
		1,                                  // in grayscale
		1, 0, 0, 0, b'b',                   // from "b"
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets a display list");
	};
	let Some(PropChange::Set(Prop::DisplayList(read))) = props.next() else {
		panic!("the op sets the display list");
	};
	let commands: Vec<Command<'_>> = read.commands().collect();
	assert_eq!(commands, [
		Command::Text {
			line,
			family: "a",
			text: "Hi",
		},
		Command::Image { rect, source: "b" },
	]);
}

#[test]
fn a_command_the_host_registered_is_its_rect_its_numbers_its_name_and_its_arguments() {
	let rect = CommandRect {
		x: 1.,
		y: 2.,
		width: 4.,
		height: 0.,
	};
	let mut list = DisplayListBuf::new(10., 10.);
	list.custom(&rect, &[0.5], "w", "{}");
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::DisplayList(
		list.as_list(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x62, 0x02,
		0x00, 0x00, 0x20, 0x41,             // 10.0 wide
		0x00, 0x00, 0x20, 0x41,             // 10.0 high
		1, 0, 0, 0,                         // one command
		36, 0, 0, 0,                        // in 36 bytes
		10,                                 // custom
		0x00, 0x00, 0x80, 0x3f,             // at x 1.0
		0x00, 0x00, 0x00, 0x40,             // and y 2.0
		0x00, 0x00, 0x80, 0x40,             // 4.0 wide
		0, 0, 0, 0,                         // and 0.0 high
		1, 0, 0, 0,                         // one number
		0x00, 0x00, 0x00, 0x3f,             // 0.5
		1, 0, 0, 0, b'w',                   // "w"
		2, 0, 0, 0, b'{', b'}',             // with {}
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets a display list");
	};
	let Some(PropChange::Set(Prop::DisplayList(read))) = props.next() else {
		panic!("the op sets the display list");
	};
	let commands: Vec<Command<'_>> = read.commands().collect();
	let [
		Command::Custom {
			rect: read_rect,
			numbers,
			name: "w",
			arguments: "{}",
		},
	] = &commands[..]
	else {
		panic!("the list has the custom command: {commands:?}");
	};
	assert_eq!(*read_rect, rect);
	assert_eq!(numbers.iter().collect::<Vec<_>>(), [0.5]);
}

#[test]
fn a_radial_gradient_in_a_clip_path_and_layers_with_a_color_matrix_and_with_a_blend_mode_is_read_back()
 {
	let stops = color_stops(&[(0.25, 0x1122_33ff), (0.75, 0x4455_66ff)]);
	let gradient = Brush::Radial {
		circle: BrushCircle {
			center_x: 0.25,
			center_y: 0.75,
			radius: 3.,
			shape: RadialShape::Ellipse,
			size: RadialSize::FarthestCorner,
		},
		gradient: BrushGradient {
			tile: TileMode::Clamp,
			stops: stops.as_records(),
			offsets: StopOffsets::NONE,
			area: Some(AREA),
		},
	};
	#[rustfmt::skip]
	let matrix = [
		1., 2., 3., 4., 5.,
		6., 7., 8., 9., 10.,
		11., 12., 13., 14., 15.,
		16., 17., 18., 19., 20.,
	];
	let outline = [Segment::MoveTo { x: 1., y: 1. }, Segment::LineTo {
		x: 4.,
		y: 5.,
	}];
	let mut list = DisplayListBuf::new(20., 30.);
	list.layer(0.5, Some(&matrix));
	list.blend(BlendMode::Multiply);
	list.layer(1., None);
	list.clip_path(FillRule::NonZero, &outline);
	list.fill(FillRule::EvenOdd, gradient, &[]);
	list.end();
	list.end();
	list.end();
	list.end();
	let list = list.as_list();
	let commands: Vec<Command<'_>> = list.commands().collect();
	let [
		Command::Layer {
			opacity: 0.5,
			color_matrix: filtered,
		},
		Command::Blend(BlendMode::Multiply),
		Command::Layer {
			opacity: 1.,
			color_matrix: unfiltered,
		},
		Command::ClipPath {
			rule: FillRule::NonZero,
			segments,
		},
		Command::Fill { brush, .. },
		Command::End,
		Command::End,
		Command::End,
		Command::End,
	] = commands.as_slice()
	else {
		panic!(
			"the list is a fill in a clip path in two layers, the inner one blended, and not {commands:?}"
		);
	};
	assert_eq!(filtered.iter().collect::<Vec<_>>(), matrix);
	assert_eq!(unfiltered.iter().len(), 0);
	assert_eq!(segments.iter().collect::<Vec<_>>(), outline);
	assert_eq!(*brush, gradient);
}

#[test]
fn a_gradient_of_one_stop_or_with_no_area_or_a_color_matrix_of_other_than_20_numbers_is_rejected() {
	#[rustfmt::skip]
	let one_stop = [
		3, 0, 0, 0, 0, 0x62, 0x02,
		0, 0, 0, 0, 0, 0, 0, 0,
		1, 0, 0, 0,
		41, 0, 0, 0,
		0, 0, 1,                            // a fill with a linear gradient
		0, 0, 0, 0,
		1,                                  // clamped
		1, 0, 0, 0,                         // of one stop
		0, 0, 0, 0, 0xff, 0, 0, 0xff,
		1,                                  // over its own area
		0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
		0, 0, 0, 0,
	];
	assert_eq!(parse_error(HEADER_BYTES, &one_stop), DecodeError {
		offset: 12 + 23 + 7,
		kind: DecodeErrorKind::Malformed { type_name: "Brush" },
	});

	#[rustfmt::skip]
	let no_area = [
		3, 0, 0, 0, 0, 0x62, 0x02,
		0, 0, 0, 0, 0, 0, 0, 0,
		1, 0, 0, 0,
		33, 0, 0, 0,
		0, 0, 1,                            // a fill with a linear gradient
		0, 0, 0, 0,
		1,                                  // clamped
		2, 0, 0, 0,                         // of two stops
		0, 0, 0, 0, 0xff, 0, 0, 0xff,
		0, 0, 0x80, 0x3f, 0xff, 0, 0, 0xff,
		0,                                  // over no area of its own
		0, 0, 0, 0,
	];
	assert_eq!(parse_error(HEADER_BYTES, &no_area), DecodeError {
		offset: 12 + 23 + 2,
		kind: DecodeErrorKind::Malformed {
			type_name: "Command"
		},
	});

	#[rustfmt::skip]
	let one_number = [
		3, 0, 0, 0, 0, 0x62, 0x02,
		0, 0, 0, 0, 0, 0, 0, 0,
		2, 0, 0, 0,
		14, 0, 0, 0,
		9, 0x00, 0x00, 0x80, 0x3f,          // a layer at opacity 1.0
		1, 0, 0, 0, 0, 0, 0, 0,             // with a matrix of one number
		4,
	];
	assert_eq!(parse_error(HEADER_BYTES, &one_number), DecodeError {
		offset: 12 + 23 + 5,
		kind: DecodeErrorKind::Malformed {
			type_name: "ColorMatrix"
		},
	});

	#[rustfmt::skip]
	let two_numbers = [
		3, 0, 0, 0, 0,
		0x0f, 0x03, 2, 0, 0, 0,             // two numbers of a color matrix
		0, 0, 0, 0, 0, 0, 0, 0,
		0, 0,
	];
	assert_eq!(parse_error(HEADER_BYTES, &two_numbers), DecodeError {
		offset: 12 + 7,
		kind: DecodeErrorKind::Malformed {
			type_name: "ColorMatrix"
		},
	});
}

#[test]
fn a_display_list_that_ends_what_it_did_not_start_or_leaves_something_open_is_rejected() {
	#[rustfmt::skip]
	let ends_nothing = [
		3, 0, 0, 0, 0, 0x62, 0x02,
		0, 0, 0, 0, 0, 0, 0, 0,
		1, 0, 0, 0,
		1, 0, 0, 0,
		4,
	];
	assert_eq!(parse_error(HEADER_BYTES, &ends_nothing), DecodeError {
		offset: 12 + 23,
		kind: DecodeErrorKind::Malformed {
			type_name: "DisplayList",
		},
	});

	#[rustfmt::skip]
	let leaves_a_clip_open = [
		3, 0, 0, 0, 0, 0x62, 0x02,
		0, 0, 0, 0, 0, 0, 0, 0,
		1, 0, 0, 0,
		17, 0, 0, 0,
		2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
	];
	assert_eq!(
		parse_error(HEADER_BYTES, &leaves_a_clip_open),
		DecodeError {
			offset: 12 + 23,
			kind: DecodeErrorKind::Malformed {
				type_name: "DisplayList",
			},
		}
	);
}

#[test]
fn the_runs_of_a_text_are_their_number_and_then_each_run_field_by_field() {
	let written = [
		TextRun {
			text_color: Some(Rgba(0x1122_33ff)),
			font_weight: Some(700.),
			font_family: Some("m"),
			strikethrough: Some(TextDecoration {
				thickness: 1.5,
				color: Some(Rgba(0x7788_99ff)),
				wavy: false,
			}),
			..TextRun::new(1, 0x0102)
		},
		TextRun {
			text_background: Some(Rgba(0x4455_66ff)),
			font_italic: Some(true),
			underline: Some(TextDecoration {
				thickness: 2.,
				color: None,
				wavy: true,
			}),
			..TextRun::new(0x0102, 0x0103)
		},
	];
	let mut runs = TextRunsBuf::default();
	for run in &written {
		runs.push(run);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TextRuns(runs.as_runs()))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		30, 0, 2, 0, 0, 0,
		1, 0, 0, 0, 2, 1, 0, 0,           // from 1 to 258
		1, 0xff, 0x33, 0x22, 0x11,        // TextColor
		0,
		1, 0x00, 0x00, 0x2f, 0x44,        // FontWeight = 700.0
		0,
		1, 1, 0, 0, 0, b'm',              // FontFamily = "m"
		0,
		1, 0x00, 0x00, 0xc0, 0x3f,        // a strikethrough 1.5 thick
		1, 0xff, 0x99, 0x88, 0x77,        // in 0x778899ff
		0,                                // and straight
		0, 0, 0, 0, 0, 0,
		0, 0, 0, 0,
		2, 1, 0, 0, 3, 1, 0, 0,           // from 258 to 259
		0,
		1, 0xff, 0x66, 0x55, 0x44,        // TextBackground
		0,
		1, 1,                             // FontItalic = true
		0,
		1, 0x00, 0x00, 0x00, 0x40,        // an underline 2.0 thick
		0,                                // in the letters' color
		1,                                // and wavy
		0,
		0, 0, 0, 0, 0, 0,
		0, 0, 0, 0,
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets the runs of a text");
	};
	let Some(PropChange::Set(Prop::TextRuns(read))) = props.next() else {
		panic!("the op sets the runs");
	};
	assert_eq!(read, runs.as_runs());
	assert_eq!(read.iter().collect::<Vec<_>>(), written);
}

#[test]
fn the_image_of_a_run_is_its_source_size_scaling_background_whether_it_is_an_overlay_and_where_it_is()
 {
	let written = TextRun {
		image: Some(InlineImage {
			source: "i",
			width: Some(2.),
			height: 0.5,
			font_scaled: true,
			background: Some(Rgba(0x1122_33ff)),
			overlay: true,
			alignment: InlineAlignment::Top,
			stack: None,
		}),
		..TextRun::new(1, 2)
	};
	let mut runs = TextRunsBuf::default();
	runs.push(&written);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TextRuns(runs.as_runs()))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		30, 0, 1, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0,           // from 1 to 2
		0, 0, 0, 0, 0, 0, 0,              // no style
		1, 1, 0, 0, 0, b'i',              // an image from "i"
		1, 0x00, 0x00, 0x00, 0x40,        // 2.0 wide
		0x00, 0x00, 0x00, 0x3f,           // 0.5 high
		1,                                // in sp
		1, 0xff, 0x33, 0x22, 0x11,        // on 0x112233ff
		1,                                // an overlay
		2,                                // at the top of its line
		0,                                // under no layers
		0, 0, 0, 0, 0,                    // no paint or shadows
		0, 0, 0, 0,                       // no features or metrics
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [format!(
		"SetProps {{ node: NodeId(3), props: [Set(TextRuns([{written:?}]))] }}"
	)]);
}

#[test]
fn the_layers_of_an_image_are_their_sources_sizes_backgrounds_and_places_and_whether_they_are_fitted()
 {
	let mut layers = ImageLayersBuf::default();
	layers.push(&ImageLayer {
		source: "l",
		width: None,
		height: 0.5,
		background: Some(Rgba(0x1122_33ff)),
		across: AnchorAlign::End,
		down: AnchorAlign::Start,
		offset_x: 2.,
		offset_y: -2.,
	});
	let written = TextRun {
		image: Some(InlineImage {
			source: "i",
			width: None,
			height: 0.5,
			font_scaled: false,
			background: None,
			overlay: false,
			alignment: InlineAlignment::Center,
			stack: Some(ImageStack {
				layers: layers.as_records(),
				fitted: true,
			}),
		}),
		..TextRun::new(1, 2)
	};
	let mut runs = TextRunsBuf::default();
	runs.push(&written);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TextRuns(runs.as_runs()))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		30, 0, 1, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0,           // from 1 to 2
		0, 0, 0, 0, 0, 0, 0,              // no style
		1, 1, 0, 0, 0, b'i',              // an image from "i"
		0,                                // as wide as its ratio makes it
		0x00, 0x00, 0x00, 0x3f,           // 0.5 high
		0, 0, 0, 0,                       // in dp, on nothing, no overlay and in the middle
		1, 1, 0, 0, 0,                    // under one layer
		1, 0, 0, 0, b'l',                 // from "l"
		0,                                // as wide as its ratio makes it
		0x00, 0x00, 0x00, 0x3f,           // 0.5 high
		1, 0xff, 0x33, 0x22, 0x11,        // on 0x112233ff
		2, 0,                             // at the end and the top
		0x00, 0x00, 0x00, 0x40,           // 2.0 past the end
		0x00, 0x00, 0x00, 0xc0,           // 2.0 above the top
		1,                                // which the image makes room for
		0, 0, 0, 0, 0,                    // no paint or shadows
		0, 0, 0, 0,                       // no features or metrics
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [format!(
		"SetProps {{ node: NodeId(3), props: [Set(TextRuns([{written:?}]))] }}"
	)]);
}

#[test]
fn a_run_has_its_font_features_size_baseline_shift_and_letter_spacing() {
	let written = TextRun {
		font_features: Some("t"),
		text_size: Some(2.),
		baseline_shift: Some(-0.5),
		letter_spacing: Some(0.5),
		..TextRun::new(1, 2)
	};
	let mut runs = TextRunsBuf::default();
	runs.push(&written);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TextRuns(runs.as_runs()))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		30, 0, 1, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0,           // from 1 to 2
		0, 0, 0, 0, 0, 0, 0, 0,           // no style or image
		0, 0, 0, 0, 0,                    // no paint or shadows
		1, 1, 0, 0, 0, b't',              // the features "t"
		1, 0x00, 0x00, 0x00, 0x40,        // 2.0 sp
		1, 0x00, 0x00, 0x00, 0xbf,        // lowered 0.5 sp
		1, 0x00, 0x00, 0x00, 0x3f,        // 0.5 apart
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [format!(
		"SetProps {{ node: NodeId(3), props: [Set(TextRuns([{written:?}]))] }}"
	)]);
}

#[test]
fn the_brush_of_a_run_is_its_kind_place_tile_stops_and_area_and_a_shadow_a_color_offset_and_blur() {
	let mut stops = ColorStopsBuf::default();
	stops.push(&ColorStop {
		at: 0.,
		color: Rgba(0x1122_33ff),
	});
	stops.push(&ColorStop {
		at: 1.,
		color: Rgba(0x4455_66ff),
	});
	let mut shadows = TextShadowsBuf::default();
	shadows.push(&TextShadow {
		color: Rgba(0x0000_0080),
		offset_x: 1.,
		offset_y: 2.,
		blur: 4.,
	});
	let written = TextRun {
		brush: Some(Brush::Radial {
			circle: BrushCircle {
				center_x: 0.5,
				center_y: 0.25,
				radius: 2.,
				shape: RadialShape::Ellipse,
				size: RadialSize::FarthestCorner,
			},
			gradient: BrushGradient {
				tile: TileMode::Repeat,
				stops: stops.as_records(),
				offsets: StopOffsets::NONE,
				area: None,
			},
		}),
		shadows: shadows.as_records(),
		..TextRun::new(1, 2)
	};
	let mut runs = TextRunsBuf::default();
	runs.push(&written);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TextRuns(runs.as_runs()))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		30, 0, 1, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0,           // from 1 to 2
		0, 0, 0, 0, 0, 0, 0, 0,           // no style and no image
		1, 2,                             // a radial brush
		0x00, 0x00, 0x00, 0x3f,           // from 0.5 across
		0x00, 0x00, 0x80, 0x3e,           // and 0.25 down
		0x00, 0x00, 0x00, 0x40,           // out to 2.0
		1, 1,                             // ellipse, farthest-corner
		2,                                // repeated
		2, 0, 0, 0,                       // through two stops
		0x00, 0x00, 0x00, 0x00, 0xff, 0x33, 0x22, 0x11,
		0x00, 0x00, 0x80, 0x3f, 0xff, 0x66, 0x55, 0x44,
		0,                                // over the run's own box
		1, 0, 0, 0,                       // one shadow
		0x80, 0x00, 0x00, 0x00,           // of 0x00000080
		0x00, 0x00, 0x80, 0x3f,           // 1.0 right
		0x00, 0x00, 0x00, 0x40,           // 2.0 down
		0x00, 0x00, 0x80, 0x40,           // blurred by 4.0
		0, 0, 0, 0,                       // no features or metrics
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [format!(
		"SetProps {{ node: NodeId(3), props: [Set(TextRuns([{written:?}]))] }}"
	)]);
}

#[test]
fn runs_cut_short_are_rejected() {
	// Two runs are promised, and the batch ends in the second, whose weight has no value.
	#[rustfmt::skip]
	let ops = [
		3, 0, 0, 0, 0,
		30, 0, 2, 0, 0, 0,
		0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 1,
	];
	assert_eq!(parse_error(HEADER_BYTES, &ops), DecodeError {
		offset: 12 + ops.len(),
		kind: DecodeErrorKind::Truncated,
	});
}

#[test]
fn a_native_view_is_kind_8_and_its_name_is_prop_500() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create(NodeId(3), NodeKind::NativeView);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::NativeViewName("v"))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		1, 3, 0, 0, 0, 8,
		3, 3, 0, 0, 0,
		0xf4, 0x01, 1, 0, 0, 0, b'v',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"Create { node: NodeId(3), kind: NativeView }",
		"SetProps { node: NodeId(3), props: [Set(NativeViewName(\"v\"))] }",
	]);
}

#[test]
fn the_arguments_of_a_native_view_are_prop_508() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::NativeViewArguments(
		"{}",
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0xfc, 0x01, 2, 0, 0, 0, b'{', b'}',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(NativeViewArguments(\"{}\"))] }",
	]);
}

#[test]
fn autofill_hints_are_prop_233() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::AutofillHints(
		"username emailAddress",
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		233, 0, 21, 0, 0, 0,
		b'u', b's', b'e', b'r', b'n', b'a', b'm', b'e', b' ',
		b'e', b'm', b'a', b'i', b'l', b'A', b'd', b'd', b'r', b'e', b's', b's',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(AutofillHints(\"username emailAddress\"))] }"
	]);
}

#[test]
fn clickable_ranges_are_prop_234_their_number_and_then_each_start_and_end() {
	let mut ranges = TextRangesBuf::default();
	ranges.push(&TextRange { start: 1, end: 2 });
	ranges.push(&TextRange {
		start: 0x0102,
		end: 0x0103,
	});
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::ClickableRanges(
		ranges.as_records(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		234, 0, 2, 0, 0, 0,
		1, 0, 0, 0, 2, 0, 0, 0,           // from 1 to 2
		2, 1, 0, 0, 3, 1, 0, 0,           // from 258 to 259
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ClickableRanges([TextRange { start: 1, end: 2 }, \
		 TextRange { start: 258, end: 259 }]))] }"
	]);
}

#[test]
fn long_press_ranges_are_prop_239_their_number_and_then_each_start_and_end() {
	let mut ranges = TextRangesBuf::default();
	ranges.push(&TextRange { start: 4, end: 9 });
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::LongPressRanges(
		ranges.as_records(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		239, 0, 1, 0, 0, 0,
		4, 0, 0, 0, 9, 0, 0, 0,           // from 4 to 9
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(LongPressRanges([TextRange { start: 4, end: 9 }]))] }"
	]);
}

#[test]
fn a_selectable_text_is_prop_235_a_byte() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Selectable(true))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		235, 0, 1,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Selectable(true))] }"
	]);
}

#[test]
fn a_test_tag_is_prop_236() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::TestTag("add-one"))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		236, 0, 7, 0, 0, 0,
		b'a', b'd', b'd', b'-', b'o', b'n', b'e',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(TestTag(\"add-one\"))] }"
	]);
}

#[test]
fn a_debug_name_is_prop_250() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::DebugName(
		"app::Row #send",
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		250, 0, 14, 0, 0, 0,
		b'a', b'p', b'p', b':', b':', b'R', b'o', b'w', b' ', b'#', b's', b'e', b'n', b'd',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(DebugName(\"app::Row #send\"))] }"
	]);
}

#[test]
fn a_scrollbar_color_is_prop_255() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::ScrollbarColor(Some(
		Rgba(0x1122_33ff),
	)))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		255, 0, 1, 0xff, 0x33, 0x22, 0x11,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ScrollbarColor(Some(Rgba(0x112233ff))))] }",
	]);
}

#[test]
fn a_click_label_is_prop_260_and_a_long_press_label_is_prop_261() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Set(Prop::ClickLabel("Open")),
		PropChange::Set(Prop::LongPressLabel("Show tip")),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		4, 1, 4, 0, 0, 0,
		b'O', b'p', b'e', b'n',
		5, 1, 8, 0, 0, 0,
		b'S', b'h', b'o', b'w', b' ', b't', b'i', b'p',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ClickLabel(\"Open\")), Set(LongPressLabel(\"Show tip\"))] }"
	]);
}

#[test]
fn a_ripple_is_prop_501() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Ripple(Some(Rgba(
		0x1122_33ff,
	))))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0xf5, 0x01, 1, 0xff, 0x33, 0x22, 0x11,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Ripple(Some(Rgba(0x112233ff))))] }",
	]);
}

#[test]
fn a_click_source_is_one_of_three_codes() {
	assert_eq!(ClickSource::from_code(0), Some(ClickSource::Touch));
	assert_eq!(ClickSource::from_code(1), Some(ClickSource::Keyboard));
	assert_eq!(ClickSource::from_code(2), Some(ClickSource::Accessibility));
	assert_eq!(ClickSource::from_code(3), None);
}

#[test]
fn a_prop_and_a_length_are_found_by_their_codes() {
	assert_eq!(PropId::from_code(4), Some(PropId::Width));
	assert_eq!(PropId::from_code(45), Some(PropId::RowGap));
	assert_eq!(PropId::from_code(15), None, "the id is retired");
	assert_eq!(Length::from_code(0, 3.), Some(Length::Auto));
	assert_eq!(Length::from_code(1, 3.), Some(Length::Dp(3.)));
	assert_eq!(Length::from_code(2, 0.5), Some(Length::Fraction(0.5)));
	assert_eq!(Length::from_code(3, 3.), None);
}

#[test]
fn the_accessibility_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::StateDescription("Half"),
			Prop::SelectableGroup(true),
			Prop::AccessibilityLabel("Go"),
			Prop::AccessibilityRole(Some(Role::Slider)),
			Prop::Checked(Some(Toggled::Mixed)),
			Prop::Selected(Some(true)),
			Prop::Expanded(Some(false)),
			Prop::Disabled(true),
			Prop::ValueRange(Some(ValueRange {
				min: 0.,
				max: 2.,
				value: 0.5,
			})),
			Prop::Adjustable(true),
			Prop::LiveRegion(LiveRegion::Assertive),
			Prop::PaneTitle("Menu"),
			Prop::Dismissable(true),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x55, 0x00, 4, 0, 0, 0,               // StateDescription = "Half"
		b'H', b'a', b'l', b'f',
		0x56, 0x00, 1,                        // SelectableGroup = true
		0x58, 0x02, 2, 0, 0, 0, b'G', b'o',   // AccessibilityLabel = "Go"
		0x59, 0x02, 1, 4,                     // AccessibilityRole = Some(Slider)
		0x5a, 0x02, 1, 2,                     // Checked = Some(Mixed)
		0x5b, 0x02, 1, 1,                     // Selected = Some(true)
		0x5c, 0x02, 1, 0,                     // Expanded = Some(false)
		0x5d, 0x02, 1,                        // Disabled = true
		0x5e, 0x02, 1,                        // ValueRange = Some
		0x00, 0x00, 0x00, 0x00,               // from 0.0
		0x00, 0x00, 0x00, 0x40,               // to 2.0
		0x00, 0x00, 0x00, 0x3f,               // at 0.5
		0x5f, 0x02, 1,                        // Adjustable = true
		0x60, 0x02, 2,                        // LiveRegion = Assertive
		0x64, 0x02, 4, 0, 0, 0,               // PaneTitle = "Menu"
		b'M', b'e', b'n', b'u',
		0x65, 0x02, 1,                        // Dismissable = true
		0, 0,
	]);
}

#[test]
fn the_custom_actions_traversal_and_collection_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::CustomActions("A\u{1f}B"),
			Prop::RoleDescription("Map"),
			Prop::MergeDescendants(true),
			Prop::TraversalBefore("x"),
			Prop::TraversalAfter("y"),
			Prop::CollectionInfo(Some(CollectionInfo {
				rows: 2,
				columns: 3,
			})),
			Prop::CollectionItemInfo(Some(CollectionItemInfo {
				row: 1,
				row_span: 1,
				column: 2,
				column_span: 2,
				heading: true,
			})),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x7f, 0x02, 3, 0, 0, 0, b'A', 0x1f, b'B', // CustomActions = "A\u{1f}B"
		0x80, 0x02, 3, 0, 0, 0, b'M', b'a', b'p', // RoleDescription = "Map"
		0x81, 0x02, 1,                            // MergeDescendants = true
		0x82, 0x02, 1, 0, 0, 0, b'x',             // TraversalBefore = "x"
		0x83, 0x02, 1, 0, 0, 0, b'y',             // TraversalAfter = "y"
		0x84, 0x02, 1, 2, 0, 0, 0, 3, 0, 0, 0,    // CollectionInfo = Some(2 by 3)
		0x85, 0x02, 1,                            // CollectionItemInfo = Some
		1, 0, 0, 0, 1, 0, 0, 0,                   // row 1, one row
		2, 0, 0, 0, 2, 0, 0, 0,                   // column 2, two columns
		1,                                        // a heading
		0, 0,
	]);
}

#[test]
fn announce_is_its_code_the_node_and_the_text() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.announce(NodeId(0), "Saved");
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		16, 0, 0, 0, 0,
		5, 0, 0, 0, b'S', b'a', b'v', b'e', b'd',
	]);
	assert_eq!(debug_ops(&bytes), [
		"Announce { node: NodeId(0), text: \"Saved\" }"
	]);
}

#[test]
fn the_long_press_and_double_tap_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::LongPressable(LongPress::Around),
			Prop::DoubleTappable(true),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		91, 0, 2, // LongPressable = Around
		92, 0, 1, // DoubleTappable = true
		0, 0,
	]);
}

#[test]
fn the_layout_report_prop_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::ReportsLayout(true))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x61, 0x02, 1, // ReportsLayout = true
		0, 0,
	]);
}

#[test]
fn the_image_source_rect_prop_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::ImageSourceRect(Some(
		SourceRect {
			x: -1,
			y: 2,
			width: 3,
			height: 0x0102,
		},
	)))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		229, 0, 1,              // ImageSourceRect = Some
		0xff, 0xff, 0xff, 0xff, // x -1
		2, 0, 0, 0,             // y 2
		3, 0, 0, 0,             // width 3
		2, 1, 0, 0,             // height 258
		0, 0,
	]);
}

#[test]
fn the_safe_area_padding_prop_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::SafeAreaPadding(
		Sides::ALL,
	))]);
	let sides = Sides::LEFT | Sides::RIGHT | Sides::BOTTOM;
	writer.set_props(NodeId(4), [PropChange::Set(Prop::SafeAreaPadding(sides))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		204, 0, 15, // SafeAreaPadding: the top 1, the right 2, the bottom 4 and the left 8
		0, 0,
		3, 4, 0, 0, 0,
		204, 0, 14, // SafeAreaPadding: the right, the bottom and the left
		0, 0,
	]);
}

#[test]
fn the_avoid_keyboard_prop_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::AvoidKeyboard(true))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		80, 0, 1, // AvoidKeyboard = true
		0, 0,
	]);
}

#[test]
fn the_transform_props_have_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::TranslateX(DefiniteLength::Dp(-2.0)),
			Prop::TranslateY(DefiniteLength::Fraction(0.5)),
			Prop::ScaleX(2.0),
			Prop::ScaleY(0.5),
			Prop::Rotation(90.0),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		205, 0, 1, 0x00, 0x00, 0x00, 0xc0,  // TranslateX = Dp(-2.0)
		206, 0, 2, 0x00, 0x00, 0x00, 0x3f,  // TranslateY = Fraction(0.5)
		207, 0, 0x00, 0x00, 0x00, 0x40,     // ScaleX = 2.0
		208, 0, 0x00, 0x00, 0x00, 0x3f,     // ScaleY = 0.5
		209, 0, 0x00, 0x00, 0xb4, 0x42,     // Rotation = 90.0
		0, 0,
	]);
}

#[test]
fn transitions_are_their_number_and_then_each_prop_and_its_timing() {
	let written = [
		Transition {
			prop: PropId::Opacity,
			timing: Timing {
				kind: TimingKind::Tween,
				duration: 200.0,
				x1: 0.25,
				y1: 0.1,
				x2: 0.25,
				y2: 1.0,
				stiffness: 0.0,
				damping_ratio: 0.0,
				delay: 50.0,
			},
		},
		Transition {
			prop: PropId::Rotation,
			timing: Timing {
				kind: TimingKind::Spring,
				duration: 0.0,
				x1: 0.0,
				y1: 0.0,
				x2: 0.0,
				y2: 0.0,
				stiffness: 400.0,
				damping_ratio: 0.5,
				delay: 0.0,
			},
		},
	];
	let mut transitions = TransitionsBuf::default();
	for transition in &written {
		transitions.push(transition);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Transitions(
		transitions.as_records(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		210, 0, 2, 0, 0, 0,
		67, 0,                              // Opacity
		0,                                  // a tween
		0x00, 0x00, 0x48, 0x43,             // of 200.0 ms
		0x00, 0x00, 0x80, 0x3e,             // x1 = 0.25
		0xcd, 0xcc, 0xcc, 0x3d,             // y1 = 0.1
		0x00, 0x00, 0x80, 0x3e,             // x2 = 0.25
		0x00, 0x00, 0x80, 0x3f,             // y2 = 1.0
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x48, 0x42,             // after 50.0 ms
		209, 0,                             // Rotation
		1,                                  // a spring
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43,             // of stiffness 400.0
		0x00, 0x00, 0x00, 0x3f,             // damped by 0.5
		0x00, 0x00, 0x00, 0x00,
		0, 0,
	]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { mut props, .. }) = batch.ops().next() else {
		panic!("the batch sets the transitions of a node");
	};
	let Some(PropChange::Set(Prop::Transitions(read))) = props.next() else {
		panic!("the op sets the transitions");
	};
	assert_eq!(read.iter().collect::<Vec<_>>(), written);
}

#[test]
fn pressed_values_are_their_number_and_then_each_prop_and_its_value() {
	let written = [Prop::Background(Rgba(0x1122_3344)), Prop::ScaleX(0.5)]
		.map(|prop| AnimatedProp::new(prop).expect("a transition can move it"));
	let mut pressed = AnimatedValuesBuf::default();
	for value in &written {
		pressed.push(value);
	}
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Pressed(
		pressed.as_records(),
	))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		211, 0, 2, 0, 0, 0,
		10, 0, 0x44, 0x33, 0x22, 0x11,      // Background
		207, 0, 0x00, 0x00, 0x00, 0x3f,     // ScaleX = 0.5
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Pressed([Background(Rgba(0x11223344)), \
		 ScaleX(0.5)]))] }"
	]);
}

#[test]
fn the_focus_props_have_the_pinned_bytes() {
	let mut focused = AnimatedValuesBuf::default();
	focused.push(&AnimatedProp::new(Prop::Background(Rgba(0x1122_3344))).expect("it moves"));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(
		NodeId(3),
		[
			Prop::Focused(focused.as_records()),
			Prop::DuplicatesParentState(true),
			Prop::DefaultFocusHighlight(false),
		]
		.map(PropChange::Set),
	);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		87, 0, 1, 0, 0, 0,                  // Focused
		10, 0, 0x44, 0x33, 0x22, 0x11,      // Background
		88, 0, 1,                           // DuplicatesParentState = true
		89, 0, 0,                           // DefaultFocusHighlight = false
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Focused([Background(Rgba(0x11223344))])), \
		 Set(DuplicatesParentState(true)), Set(DefaultFocusHighlight(false))] }"
	]);
}

#[test]
fn occlude_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Occlude(true))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		90, 0, 1,                           // Occlude = true
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Occlude(true))] }"
	]);
}

#[test]
fn a_place_in_the_tab_order_has_the_pinned_bytes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Set(Prop::TabIndex(-2)),
		PropChange::Set(Prop::TabGroup(true)),
		PropChange::Set(Prop::TabStop(false)),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		94, 0, 254, 255, 255, 255,          // TabIndex = -2
		95, 0, 1,                           // TabGroup = true
		96, 0, 0,                           // TabStop = false
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(TabIndex(-2)), Set(TabGroup(true)), \
		 Set(TabStop(false))] }"
	]);
}

#[test]
fn enter_is_its_code_the_node_and_the_values_its_props_start_from() {
	let mut from = AnimatedValuesBuf::default();
	from.push(&AnimatedProp::new(Prop::Opacity(0.)).expect("a transition can move it"));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.enter(NodeId(9), from.as_records());
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		20, 9, 0, 0, 0,
		1, 0, 0, 0,
		67, 0, 0, 0, 0, 0,     // Opacity = 0
	]);
	assert_eq!(debug_ops(&bytes), [
		"Enter { node: NodeId(9), from: [Opacity(0.0)] }"
	]);
}

#[test]
fn only_a_prop_that_a_transition_can_move_has_an_animated_value() {
	assert_eq!(AnimatedProp::new(Prop::Clickable(true)), None);
	assert_eq!(AnimatedProp::new(Prop::MinWidth(Length::Dp(1.))), None);
	assert_eq!(
		AnimatedProp::new(Prop::Opacity(0.5)).map(AnimatedProp::prop),
		Some(Prop::Opacity(0.5))
	);
	assert_eq!(
		AnimatedProp::new(Prop::MarginLeft(Length::Auto)).map(AnimatedProp::prop),
		Some(Prop::MarginLeft(Length::Auto))
	);
}

#[test]
fn each_prop_that_an_entrance_moves_is_one_that_a_transition_can_move() {
	for id in AnimatedProp::DRAWN {
		assert!(AnimatedProp::IDS.contains(id), "{id:?}");
	}
}

#[test]
fn an_accessibility_action_is_one_of_four_codes() {
	assert_eq!(
		AccessibilityAction::from_code(0),
		Some(AccessibilityAction::SetValue)
	);
	assert_eq!(
		AccessibilityAction::from_code(1),
		Some(AccessibilityAction::Increment)
	);
	assert_eq!(
		AccessibilityAction::from_code(2),
		Some(AccessibilityAction::Decrement)
	);
	assert_eq!(
		AccessibilityAction::from_code(3),
		Some(AccessibilityAction::Dismiss)
	);
	assert_eq!(AccessibilityAction::from_code(4), None);
}

#[test]
fn a_pointer_phase_is_one_of_five_codes() {
	assert_eq!(PointerPhase::from_code(0), Some(PointerPhase::Down));
	assert_eq!(PointerPhase::from_code(1), Some(PointerPhase::Move));
	assert_eq!(PointerPhase::from_code(2), Some(PointerPhase::Up));
	assert_eq!(PointerPhase::from_code(3), Some(PointerPhase::Cancel));
	assert_eq!(PointerPhase::from_code(4), Some(PointerPhase::Hover));
	assert_eq!(PointerPhase::from_code(5), None);
}

#[test]
fn an_image_load_is_read_from_its_code() {
	assert_eq!(ImageLoad::from_code(0), Some(ImageLoad::Loading));
	assert_eq!(ImageLoad::from_code(1), Some(ImageLoad::Loaded));
	assert_eq!(ImageLoad::from_code(2), Some(ImageLoad::Failed));
	assert_eq!(ImageLoad::from_code(3), None);
}

#[test]
fn delete_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.delete(NodeId(0x0a0b_0c0d));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [2, 0x0d, 0x0c, 0x0b, 0x0a]);
	assert_eq!(debug_ops(&bytes), ["Delete { node: NodeId(168496141) }"]);
}

#[test]
fn a_batch_can_hold_only_a_command() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.focus(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [6, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["Focus { node: NodeId(9) }"]);
}

#[test]
fn blur_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.blur(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [11, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["Blur { node: NodeId(9) }"]);
}

#[test]
fn finish_activity_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.finish_activity(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [13, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["FinishActivity { node: NodeId(9) }"]);
}

#[test]
fn attach_again_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.attach_again(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [14, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["AttachAgain { node: NodeId(9) }"]);
}

#[test]
fn show_overlay_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.show_overlay(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [100, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["ShowOverlay { node: NodeId(9) }"]);
}

#[test]
fn request_frame_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.request_frame(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [21, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["RequestFrame { node: NodeId(9) }"]);
}

#[test]
fn request_drawn_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.request_drawn(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [101, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["RequestDrawn { node: NodeId(9) }"]);
}

#[test]
fn set_system_bar_icons_is_its_code_the_node_and_an_option_for_each_bar() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_system_bar_icons(NodeId(9), Some(SystemBarIcons::Light), None);
	writer.set_system_bar_icons(NodeId(9), None, Some(SystemBarIcons::Dark));
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		22, 9, 0, 0, 0, 1, 1, 0,
		22, 9, 0, 0, 0, 0, 1, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetSystemBarIcons { node: NodeId(9), status: Some(Light), navigation: None }",
		"SetSystemBarIcons { node: NodeId(9), status: None, navigation: Some(Dark) }",
	]);
}

#[test]
fn scroll_to_is_its_code_the_node_and_two_floats() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.scroll_to(NodeId(9), 1., -2.);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		7, 9, 0, 0, 0, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0xc0
	]);
	assert_eq!(debug_ops(&bytes), [
		"ScrollTo { node: NodeId(9), x: 1.0, y: -2.0 }"
	]);
}

#[test]
fn animate_scroll_to_is_its_code_the_node_two_floats_and_the_timing() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.animate_scroll_to(NodeId(9), 1., -2., Timing {
		kind: TimingKind::Spring,
		duration: 0.0,
		x1: 0.0,
		y1: 0.0,
		x2: 0.0,
		y2: 0.0,
		stiffness: 400.0,
		damping_ratio: 0.5,
		delay: 0.0,
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		23, 9, 0, 0, 0,
		0x00, 0x00, 0x80, 0x3f,
		0x00, 0x00, 0x00, 0xc0,
		1,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43,
		0x00, 0x00, 0x00, 0x3f,
		0x00, 0x00, 0x00, 0x00,
	]);
	assert_eq!(debug_ops(&bytes), [
		"AnimateScrollTo { node: NodeId(9), x: 1.0, y: -2.0, timing: Timing { kind: Spring, \
		 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } }"
	]);
}

#[test]
fn list_splice_is_its_code_the_node_and_four_numbers() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_splice(NodeId(9), 0x0102, 3, 4, 5);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		8, 9, 0, 0, 0,
		2, 1, 0, 0,
		3, 0, 0, 0,
		4, 0, 0, 0,
		5, 0, 0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListSplice { node: NodeId(9), version: 258, start: 3, removed: 4, inserted: 5 }"
	]);
}

#[test]
fn list_rows_is_its_code_the_node_the_first_row_and_the_nodes() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_rows(NodeId(9), 0x0102, &[NodeId(4), NodeId(6)]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		9, 9, 0, 0, 0,
		2, 1, 0, 0,
		2, 0, 0, 0, 4, 0, 0, 0, 6, 0, 0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListRows { node: NodeId(9), start: 258, rows: [NodeId(4), NodeId(6)] }"
	]);
}

#[test]
fn list_scroll_to_is_its_code_the_node_the_version_the_row_and_a_float() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_scroll_to(NodeId(9), 7, 0x0102, -2.);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		10, 9, 0, 0, 0,
		7, 0, 0, 0,
		2, 1, 0, 0,
		0x00, 0x00, 0x00, 0xc0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListScrollTo { node: NodeId(9), version: 7, row: 258, offset: -2.0 }"
	]);
}

#[test]
fn list_animate_scroll_to_is_its_code_the_node_the_version_the_row_and_a_float() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_animate_scroll_to(NodeId(9), 7, 0x0102, -2.);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		55, 9, 0, 0, 0,
		7, 0, 0, 0,
		2, 1, 0, 0,
		0x00, 0x00, 0x00, 0xc0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListAnimateScrollTo { node: NodeId(9), version: 7, row: 258, offset: -2.0 }"
	]);
}

#[test]
fn list_scroll_to_start_is_its_code_the_node_and_the_version() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_scroll_to_start(NodeId(9), 0x0102);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [50, 9, 0, 0, 0, 2, 1, 0, 0]);
	assert_eq!(debug_ops(&bytes), [
		"ListScrollToStart { node: NodeId(9), version: 258 }"
	]);
}

#[test]
fn list_pause_following_is_its_code_the_node_and_the_version() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_pause_following(NodeId(9), 0x0102);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [57, 9, 0, 0, 0, 2, 1, 0, 0]);
	assert_eq!(debug_ops(&bytes), [
		"ListPauseFollowing { node: NodeId(9), version: 258 }"
	]);
}

#[test]
fn list_scroll_by_is_its_code_the_node_and_a_float() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_scroll_by(NodeId(9), -2.);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [86, 9, 0, 0, 0, 0, 0, 0, 0xc0]);
	assert_eq!(debug_ops(&bytes), [
		"ListScrollBy { node: NodeId(9), distance: -2.0 }"
	]);
}

#[test]
fn list_wanted_is_its_code_the_node_and_the_rows() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_wanted(NodeId(9), 0x0102, 0x0304);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		51, 9, 0, 0, 0, 2, 1, 0, 0, 4, 3, 0, 0
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListWanted { node: NodeId(9), start: 258, end: 772 }"
	]);
}

#[test]
fn scroll_to_node_is_its_code_the_node_its_target_and_where_along_each_axis() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.scroll_to_node(
		NodeId(9),
		NodeId(0x0102),
		RevealAt::Nearest,
		RevealAt::Start,
	);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		85, 9, 0, 0, 0, 2, 1, 0, 0, 0, 1
	]);
	assert_eq!(debug_ops(&bytes), [
		"ScrollToNode { node: NodeId(9), target: NodeId(258), x: Nearest, y: Start }"
	]);
}

#[test]
fn list_reveal_is_its_code_the_node_the_version_the_row_and_where() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_reveal(NodeId(9), 7, 0x0102, RevealAt::Center);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		52, 9, 0, 0, 0, 7, 0, 0, 0, 2, 1, 0, 0, 2
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListReveal { node: NodeId(9), version: 7, row: 258, at: Center }"
	]);
}

#[test]
fn list_animate_reveal_is_its_code_the_node_the_version_the_row_and_where() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_animate_reveal(NodeId(9), 7, 0x0102, RevealAt::End);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		56, 9, 0, 0, 0, 7, 0, 0, 0, 2, 1, 0, 0, 3
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListAnimateReveal { node: NodeId(9), version: 7, row: 258, at: End }"
	]);
}

#[test]
fn list_refreshed_is_its_code_and_the_node() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_refreshed(NodeId(9));
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [53, 9, 0, 0, 0]);
	assert_eq!(debug_ops(&bytes), ["ListRefreshed { node: NodeId(9) }"]);
}

#[test]
fn list_move_is_its_code_the_node_the_version_and_the_rows() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.list_move(NodeId(9), 7, 0x0102, 3);
	let bytes = writer.finish();
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		54, 9, 0, 0, 0, 7, 0, 0, 0, 2, 1, 0, 0, 3, 0, 0, 0
	]);
	assert_eq!(debug_ops(&bytes), [
		"ListMove { node: NodeId(9), version: 7, from: 258, to: 3 }"
	]);
}

#[test]
fn set_text_is_its_code_the_node_the_base_whether_it_is_forced_the_text_and_the_selection() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_text(NodeId(9), 0x0102, true, "hé", TextRange {
		start: 1,
		end: 2,
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		12, 9, 0, 0, 0,
		2, 1, 0, 0,
		1,
		3, 0, 0, 0, b'h', 0xc3, 0xa9,
		1, 0, 0, 0, 2, 0, 0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetText { node: NodeId(9), base: 258, forced: true, text: \"hé\", selection: TextRange { \
		 start: 1, end: 2 } }"
	]);
}

#[test]
fn a_batch_with_no_ops_is_valid() {
	let bytes = BatchWriter::new(Vec::new(), HEADER).finish();
	assert_eq!(bytes, HEADER_BYTES);
	assert_eq!(debug_ops(&bytes), [""; 0]);
}

#[test]
fn the_writer_clears_the_buffer_it_reuses() {
	let reused = BatchWriter::new(hello(), HEADER).finish();
	assert_eq!(reused, HEADER_BYTES);
}

#[test]
fn the_writer_is_empty_until_its_first_op() {
	let mut writer = BatchWriter::new(hello(), HEADER);
	assert!(
		writer.is_empty(),
		"the header and a reused buffer's old bytes are not ops"
	);
	writer.set_root(NodeId(0));
	assert!(!writer.is_empty(), "`SetRoot` is an op");
}

#[test]
fn a_batch_cut_short_is_rejected_unless_the_cut_is_between_ops() {
	let bytes = hello();
	let op_ends = [12, 18, 24, 57, 78, 91, 96];
	assert_eq!(
		bytes.len(),
		96,
		"`op_ends` lists the end of every op in the hello batch"
	);
	for len in 0..=bytes.len() {
		let result = Batch::parse(&bytes[..len]).map(|batch| batch.ops().count());
		if let Some(ops) = op_ends.iter().position(|&end| end == len) {
			assert_eq!(
				result,
				Ok(ops),
				"a batch cut after {ops} ops, at byte {len}, is whole"
			);
		} else {
			let kind = result
				.expect_err("a batch cut inside an op is not whole")
				.kind;
			assert_eq!(kind, DecodeErrorKind::Truncated, "cut at byte {len}");
		}
	}
}

#[test]
fn a_cut_is_reported_at_the_read_that_ran_out() {
	let bytes = hello();
	let truncated_at = |offset| DecodeError {
		offset,
		kind: DecodeErrorKind::Truncated,
	};
	// The first op's node id starts at byte 13.
	assert_eq!(Batch::parse(&bytes[..14]), Err(truncated_at(13)));
	// The first prop id of the first `SetProps` starts at byte 29.
	assert_eq!(Batch::parse(&bytes[..30]), Err(truncated_at(29)));
	// The text's two bytes start at byte 68.
	assert_eq!(Batch::parse(&bytes[..69]), Err(truncated_at(68)));
}

fn parse_error(header: [u8; 12], ops: &[u8]) -> DecodeError {
	let bytes = [&header[..], ops].concat();
	Batch::parse(&bytes).expect_err("the batch is malformed")
}

#[test]
fn another_wire_version_is_rejected_with_both_versions() {
	let mut header = HEADER_BYTES;
	header[0] = 24;
	let error = parse_error(header, &[]);
	assert_eq!(error, DecodeError {
		offset: 0,
		kind: DecodeErrorKind::UnsupportedVersion { found: 24 },
	});
	assert_eq!(
		error.to_string(),
		"batch has wire version 24 and this library reads version 25"
	);
}

#[test]
fn unknown_codes_are_rejected_where_they_occur() {
	let unknown = |type_name, code| DecodeErrorKind::UnknownCode { type_name, code };
	let cases: [(&[u8], usize, DecodeErrorKind); 26] = [
		(&[0, 0, 0, 0, 0], 12, unknown("OpCode", 0)),
		(&[1, 0, 0, 0, 0, 200], 17, unknown("NodeKind", 200)),
		(&[3, 0, 0, 0, 0, 0xff, 0x7f], 17, unknown("PropId", 0x7fff)),
		(&[3, 0, 0, 0, 0, 1, 0, 9], 19, unknown("Display", 9)),
		(&[3, 0, 0, 0, 0, 4, 0, 3], 19, unknown("LengthTag", 3)),
		// A padding is never automatic.
		(&[3, 0, 0, 0, 0, 6, 0, 0], 19, unknown("DefiniteLength", 0)),
		(&[3, 0, 0, 0, 0, 14, 0, 2], 19, unknown("bool", 2)),
		(&[3, 0, 0, 0, 0, 204, 0, 16], 19, unknown("Sides", 16)),
		(&[3, 0, 0, 0, 0, 16, 0, 3], 19, unknown("PointerEvents", 3)),
		(&[3, 0, 0, 0, 0, 18, 0, 2], 19, unknown("ListAlignment", 2)),
		(&[3, 0, 0, 0, 0, 23, 0, 4], 19, unknown("TextAlign", 4)),
		(&[3, 0, 0, 0, 0, 44, 0, 0], 19, unknown("DefiniteLength", 0)),
		(&[3, 0, 0, 0, 0, 46, 0, 1, 7], 20, unknown("AlignItems", 7)),
		(
			&[3, 0, 0, 0, 0, 49, 0, 1, 9],
			20,
			unknown("AlignContent", 9),
		),
		(&[3, 0, 0, 0, 0, 57, 0, 2], 19, unknown("Position", 2)),
		(&[3, 0, 0, 0, 0, 73, 0, 6], 19, unknown("InputType", 6)),
		(&[3, 0, 0, 0, 0, 74, 0, 6], 19, unknown("ImeAction", 6)),
		(&[12, 0, 0, 0, 0, 0, 0, 0, 0, 2], 21, unknown("bool", 2)),
		(&[3, 0, 0, 0, 0, 0x59, 0x02, 1, 9], 20, unknown("Role", 9)),
		(
			&[3, 0, 0, 0, 0, 0x5a, 0x02, 1, 3],
			20,
			unknown("Toggled", 3),
		),
		(
			&[3, 0, 0, 0, 0, 0x60, 0x02, 3],
			19,
			unknown("LiveRegion", 3),
		),
		(
			&[3, 0, 0, 0, 0, 210, 0, 1, 0, 0, 0, 0xff, 0x7f],
			23,
			unknown("PropId", 0x7fff),
		),
		(
			&[3, 0, 0, 0, 0, 210, 0, 1, 0, 0, 0, 67, 0, 2],
			25,
			unknown("TimingKind", 2),
		),
		// A pressed value only sets a prop: it is no reset, and no binding, whose flag is 0x4000.
		(
			&[3, 0, 0, 0, 0, 211, 0, 1, 0, 0, 0, 67, 0x80],
			23,
			unknown("PropId", 0x8043),
		),
		(
			&[3, 0, 0, 0, 0, 211, 0, 1, 0, 0, 0, 67, 0x40],
			23,
			unknown("PropId", 0x4043),
		),
		(
			&[3, 0, 0, 0, 0, 211, 0, 1, 0, 0, 0, 14, 0, 1],
			23,
			DecodeErrorKind::Malformed {
				type_name: "AnimatedProp",
			},
		),
	];
	for (ops, offset, kind) in cases {
		assert_eq!(parse_error(HEADER_BYTES, ops), DecodeError { offset, kind });
	}
}

#[test]
fn a_reset_of_an_unknown_prop_is_rejected() {
	let error = parse_error(HEADER_BYTES, &[3, 0, 0, 0, 0, 0xff, 0xff]);
	assert_eq!(error.kind, DecodeErrorKind::UnknownCode {
		type_name: "PropId",
		code: 0xffff,
	});
}

#[test]
fn text_that_is_not_utf8_is_rejected() {
	let error = parse_error(HEADER_BYTES, &[3, 0, 0, 0, 0, 11, 0, 1, 0, 0, 0, 0xff]);
	assert_eq!(error, DecodeError {
		offset: 19,
		kind: DecodeErrorKind::InvalidUtf8,
	});
}

#[test]
fn a_child_count_larger_than_the_batch_is_rejected() {
	// 0x4000_0001 children: the byte length wraps to 4 in 32 bits, which is what follows.
	let error = parse_error(HEADER_BYTES, &[4, 0, 0, 0, 0, 1, 0, 0, 0x40, 1, 0, 0, 0]);
	assert_eq!(error, DecodeError {
		offset: 21,
		kind: DecodeErrorKind::Truncated,
	});
}

fn rows<const N: usize>(given: [(u32, u32); N]) -> Rows {
	let mut rows = Rows::default();
	for (index, node) in given {
		assert_eq!(
			rows.set(index, NodeId(node)),
			None,
			"each row is given once"
		);
	}
	rows
}

fn given(rows: &Rows) -> Vec<(u32, u32)> {
	rows.iter().map(|(index, node)| (index, node.0)).collect()
}

#[test]
fn rows_are_kept_in_the_order_of_the_list_however_they_are_given() {
	let rows = rows([(7, 1), (2, 2), (5, 3)]);
	assert_eq!(given(&rows), [(2, 2), (5, 3), (7, 1)]);
	assert_eq!(rows.get(5), Some(NodeId(3)));
	assert_eq!(rows.get(6), None, "the row has no node");
}

#[test]
fn a_row_that_is_given_another_node_returns_the_one_it_had() {
	let mut rows = rows([(2, 2), (5, 3)]);
	assert_eq!(rows.set(5, NodeId(9)), Some(NodeId(3)));
	assert_eq!(given(&rows), [(2, 2), (5, 9)]);
}

#[test]
fn a_node_that_is_removed_leaves_its_row_without_one() {
	let mut rows = rows([(2, 2), (5, 3)]);
	assert_eq!(rows.remove(NodeId(2)), Some(2));
	assert_eq!(
		rows.remove(NodeId(2)),
		None,
		"the node shows no row any more"
	);
	assert_eq!(given(&rows), [(5, 3)]);
}

#[test]
fn a_splice_returns_the_nodes_of_the_rows_it_removes_and_moves_the_rows_after_them() {
	let mut rows = rows([(1, 1), (2, 2), (3, 3), (4, 4), (9, 9)]);
	let removed: Vec<NodeId> = rows.splice(2, 2, 5).collect();
	assert_eq!(removed, [NodeId(2), NodeId(3)]);
	assert_eq!(
		given(&rows),
		[(1, 1), (7, 4), (12, 9)],
		"two rows went and five came, so the rows after them are three further on"
	);
}

#[test]
fn a_splice_that_only_inserts_moves_the_row_at_its_start() {
	let mut rows = rows([(1, 1), (2, 2)]);
	assert_eq!(rows.splice(2, 0, 3).count(), 0);
	assert_eq!(given(&rows), [(1, 1), (5, 2)]);
}

#[test]
fn a_splice_whose_removed_nodes_are_not_read_still_removes_them() {
	let mut rows = rows([(1, 1), (2, 2), (3, 3)]);
	drop(rows.splice(1, 2, 0));
	assert_eq!(given(&rows), [(1, 3)]);
}

#[test]
fn a_moved_row_keeps_its_node_and_the_rows_between_shift_toward_where_it_was() {
	let mut rows = rows([(1, 1), (2, 2), (3, 3), (5, 5), (8, 8)]);
	rows.move_row(2, 5);
	assert_eq!(
		given(&rows),
		[(1, 1), (2, 3), (4, 5), (5, 2), (8, 8)],
		"rows 3 to 5 moved up as row 2 went down to 5"
	);
	rows.move_row(5, 1);
	assert_eq!(
		given(&rows),
		[(1, 2), (2, 1), (3, 3), (5, 5), (8, 8)],
		"rows 1 to 4 moved down as row 5 went up to 1"
	);
}

#[test]
fn the_value_ops_are_their_code_the_value_and_their_fields() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(5), 0.5, ValueSource::Free);
	writer.set_value(ValueId(5), 1.0);
	writer.observe_value(ValueId(5), true);
	writer.animate_value(ValueId(5), 2, 0.0, Timing {
		kind: TimingKind::Spring,
		duration: 0.0,
		x1: 0.0,
		y1: 0.0,
		x2: 0.0,
		y2: 0.0,
		stiffness: 400.0,
		damping_ratio: 0.5,
		delay: 0.0,
	});
	writer.delete_value(ValueId(5));
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 5, 0, 0, 0, 0x00, 0x00, 0x00, 0x3f, 0,  // CreateValue 5 at 0.5, Free
		72, 5, 0, 0, 0, 0x00, 0x00, 0x80, 0x3f,     // SetValue 5 to 1.0
		73, 5, 0, 0, 0, 1,                          // ObserveValue 5
		74, 5, 0, 0, 0,                             // AnimateValue 5
		2, 0, 0, 0,                                 // with token 2
		0x00, 0x00, 0x00, 0x00,                     // to 0.0
		1,                                          // with a spring
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43,                     // of stiffness 400.0
		0x00, 0x00, 0x00, 0x3f,                     // and damping ratio 0.5
		0x00, 0x00, 0x00, 0x00,
		71, 5, 0, 0, 0,                             // DeleteValue 5
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(5), number: 0.5, source: Free }",
		"SetValue { value: ValueId(5), number: 1.0 }",
		"ObserveValue { value: ValueId(5), observed: true }",
		"AnimateValue { value: ValueId(5), token: 2, target: 0.0, timing: Timing { kind: Spring, \
		 duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } }",
		"DeleteValue { value: ValueId(5) }",
	]);
}

#[test]
fn a_looping_source_is_its_kind_its_period_and_how_it_repeats() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(6), 0.0, ValueSource::Looping {
		period: 1000.0,
		repeat: Repeat::Reverse,
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 6, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 6 at 0.0
		1, 0x00, 0x00, 0x7a, 0x44, 1,           // Looping over 1000.0 ms, reversing
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(6), number: 0.0, source: Looping { period: 1000.0, repeat: \
		 Reverse } }"
	]);
}

#[test]
fn a_source_that_no_engine_writes_is_rejected() {
	let create = |source: &[u8]| {
		let ops = [&[70, 6, 0, 0, 0, 0, 0, 0, 0][..], source].concat();
		parse_error(HEADER_BYTES, &ops)
	};
	let at_source = 12 + 9;
	assert_eq!(create(&[8]), DecodeError {
		offset: at_source,
		kind: DecodeErrorKind::UnknownCode {
			type_name: "ValueSourceKind",
			code: 8,
		},
	});
	let period_malformed = DecodeError {
		offset: at_source + 1,
		kind: DecodeErrorKind::Malformed {
			type_name: "ValueSource",
		},
	};
	for period in [0.0_f32, -1.0, f32::INFINITY, f32::NAN] {
		let source = [&[1][..], &period.to_le_bytes(), &[0]].concat();
		assert_eq!(create(&source), period_malformed, "a period of {period}");
	}
	let source = [&[1][..], &1000.0_f32.to_le_bytes(), &[2]].concat();
	assert_eq!(create(&source), DecodeError {
		offset: at_source + 5,
		kind: DecodeErrorKind::UnknownCode {
			type_name: "Repeat",
			code: 2,
		},
	});
	assert_eq!(create(&[2, 2]), DecodeError {
		offset: at_source + 1,
		kind: DecodeErrorKind::UnknownCode {
			type_name: "Axis",
			code: 2,
		},
	});
	let range_malformed = DecodeError {
		offset: at_source + 2,
		kind: DecodeErrorKind::Malformed {
			type_name: "ValueSource",
		},
	};
	for (min, max) in [
		(f32::NAN, 1.0_f32),
		(f32::NEG_INFINITY, 1.0),
		(0.0, f32::INFINITY),
		(1.0, 0.0),
	] {
		let source = [&[3, 1][..], &min.to_le_bytes(), &max.to_le_bytes()].concat();
		assert_eq!(create(&source), range_malformed, "from {min} to {max}");
	}
	let length_malformed = DecodeError {
		offset: at_source + 7,
		kind: DecodeErrorKind::Malformed {
			type_name: "ValueSource",
		},
	};
	for (scale, offset) in [(f32::NAN, 0.0_f32), (1.0, f32::INFINITY)] {
		let source = [
			&[6, 1, 0, 0, 0, 0, 2][..],
			&scale.to_le_bytes(),
			&offset.to_le_bytes(),
		]
		.concat();
		assert_eq!(
			create(&source),
			length_malformed,
			"{scale} times a height, plus {offset}"
		);
	}
}

#[test]
fn a_scroll_source_is_its_kind_its_axis_and_for_the_movement_its_range() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(6), 0.0, ValueSource::ScrollOffset {
		axis: Axis::Vertical,
	});
	writer.create_value(ValueId(7), 0.0, ValueSource::ScrollMovement {
		axis: Axis::Horizontal,
		min: 0.0,
		max: 56.0,
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 6, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 6 at 0.0
		2, 1,                                   // the vertical offset
		70, 7, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 7 at 0.0
		3, 0,                                   // the horizontal movement
		0x00, 0x00, 0x00, 0x00,                 // from 0.0
		0x00, 0x00, 0x60, 0x42,                 // to 56.0
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(6), number: 0.0, source: ScrollOffset { axis: Vertical } }",
		"CreateValue { value: ValueId(7), number: 0.0, source: ScrollMovement { axis: \
		 Horizontal, min: 0.0, max: 56.0 } }",
	]);
}

#[test]
fn a_scroll_movement_to_a_frame_is_its_axis_and_the_frame_length_it_goes_to() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(7), 0.0, ValueSource::ScrollMovementToFrame {
		axis: Axis::Vertical,
		frame: FrameId(3),
		quantity: FrameQuantity::Height,
		scale: -1.0,
		offset: 8.0,
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 7, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 7 at 0.0
		6, 1,                                   // the vertical movement to a frame
		3, 0, 0, 0,                             // frame 3
		2,                                      // its height
		0x00, 0x00, 0x80, 0xbf,                 // times -1.0
		0x00, 0x00, 0x00, 0x41,                 // plus 8.0
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(7), number: 0.0, source: ScrollMovementToFrame { axis: \
		 Vertical, frame: FrameId(3), quantity: Height, scale: -1.0, offset: 8.0 } }"
	]);
}

#[test]
fn a_scroll_movement_may_be_kept_at_one_number() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(7), 8.0, ValueSource::ScrollMovement {
		axis: Axis::Vertical,
		min: 8.0,
		max: 8.0,
	});
	assert_eq!(debug_ops(&writer.finish()), [
		"CreateValue { value: ValueId(7), number: 8.0, source: ScrollMovement { axis: Vertical, \
		 min: 8.0, max: 8.0 } }"
	]);
}

#[test]
fn a_press_source_is_its_kind_and_its_two_timings() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(6), 0.0, ValueSource::Pressed {
		press: Timing {
			kind: TimingKind::Tween,
			duration: 100.0,
			x1: 0.0,
			y1: 0.0,
			x2: 1.0,
			y2: 1.0,
			stiffness: 0.0,
			damping_ratio: 0.0,
			delay: 0.0,
		},
		release: Timing {
			kind: TimingKind::Spring,
			duration: 0.0,
			x1: 0.0,
			y1: 0.0,
			x2: 0.0,
			y2: 0.0,
			stiffness: 400.0,
			damping_ratio: 0.5,
			delay: 0.0,
		},
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 6, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 6 at 0.0
		4,                                      // pressed
		0,                                      // with a tween
		0x00, 0x00, 0xc8, 0x42,                 // of 100.0 ms
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x80, 0x3f,
		0x00, 0x00, 0x80, 0x3f,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		1,                                      // released with a spring
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43,                 // of stiffness 400.0
		0x00, 0x00, 0x00, 0x3f,                 // and damping ratio 0.5
		0x00, 0x00, 0x00, 0x00,
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(6), number: 0.0, source: Pressed { press: Timing { kind: \
		 Tween, duration: 100.0, x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0, stiffness: 0.0, \
		 damping_ratio: 0.0, delay: 0.0 }, release: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, \
		 x2: 0.0, y2: 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 } } }"
	]);
}

#[test]
fn a_back_source_is_its_kind_and_its_timing() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(6), 0.0, ValueSource::Back {
		settle: Timing {
			kind: TimingKind::Spring,
			duration: 0.0,
			x1: 0.0,
			y1: 0.0,
			x2: 0.0,
			y2: 0.0,
			stiffness: 400.0,
			damping_ratio: 0.5,
			delay: 0.0,
		},
	});
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 6, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 6 at 0.0
		5,                                      // back-linked
		1,                                      // settled with a spring
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43,                 // of stiffness 400.0
		0x00, 0x00, 0x00, 0x3f,                 // and damping ratio 0.5
		0x00, 0x00, 0x00, 0x00,
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(6), number: 0.0, source: Back { settle: Timing { kind: \
		 Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0, stiffness: 400.0, \
		 damping_ratio: 0.5, delay: 0.0 } } }"
	]);
}

#[test]
fn a_refresh_pull_source_is_its_kind() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.create_value(ValueId(8), 0.0, ValueSource::RefreshPull);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		70, 8, 0, 0, 0, 0x00, 0x00, 0x00, 0x00, // CreateValue 8 at 0.0
		7,                                      // pulled to refresh
	]);
	assert_eq!(debug_ops(&bytes), [
		"CreateValue { value: ValueId(8), number: 0.0, source: RefreshPull }"
	]);
}

#[test]
fn a_node_s_back_value_is_whether_it_has_one_and_its_id() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Set(Prop::BackValue(Some(ValueId(5)))),
		PropChange::Set(Prop::BackValue(None)),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		84, 0, 1, 5, 0, 0, 0, // BackValue 5
		84, 0, 0,             // BackValue none
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(BackValue(Some(ValueId(5)))), \
		 Set(BackValue(None))] }"
	]);
}

#[test]
fn a_node_s_scroll_and_press_values_are_their_count_and_their_ids() {
	let mut scrolled = ValueIdsBuf::default();
	scrolled.push(&ValueId(4));
	scrolled.push(&ValueId(9));
	let mut pressed = ValueIdsBuf::default();
	pressed.push(&ValueId(5));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		PropChange::Set(Prop::ScrollValues(scrolled.as_records())),
		PropChange::Set(Prop::PressValues(pressed.as_records())),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		81, 0, 2, 0, 0, 0, // ScrollValues, two of them
		4, 0, 0, 0,
		9, 0, 0, 0,
		82, 0, 1, 0, 0, 0, // PressValues, one
		5, 0, 0, 0,
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(ScrollValues([ValueId(4), ValueId(9)])), \
		 Set(PressValues([ValueId(5)]))] }"
	]);
}

#[test]
fn a_drag_is_its_kind_axis_value_bounds_travel_snap_points_settle_content_bound_presses_thresholds_and_coast()
 {
	let mut snap_points = SnapPointsBuf::default();
	snap_points.push(&0.);
	snap_points.push(&1.);
	let mut presses = ValueIdsBuf::default();
	presses.push(&ValueId(6));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Drag(Some(Drag {
		kind: DragKind::Position,
		axis: Axis::Vertical,
		value: ValueId(5),
		min: 0.,
		max: 1.,
		travel_unit: TravelUnit::OwnSize,
		travel: -1.,
		snap_points: snap_points.as_records(),
		settle: Timing {
			kind: TimingKind::Spring,
			duration: 0.,
			x1: 0.,
			y1: 0.,
			x2: 0.,
			y2: 0.,
			stiffness: 400.,
			damping_ratio: 0.5,
			delay: 0.,
		},
		scrolls_content_at: ContentScroll::End,
		presses: presses.as_records(),
		velocity_threshold: Some(125.),
		positional_threshold: None,
		coast: Some(2.),
		after_long_press: true,
	})))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		83, 0, 1,               // Drag, some
		1,                      // of position
		1,                      // vertical
		5, 0, 0, 0,             // value 5
		0x00, 0x00, 0x00, 0x00, // from 0.0
		0x00, 0x00, 0x80, 0x3f, // to 1.0
		1,                      // over the node's own size
		0x00, 0x00, 0x80, 0xbf, // times -1.0
		2, 0, 0, 0,             // two snap points
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x80, 0x3f,
		1,                      // settled with a spring
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0x00, 0x00,
		0x00, 0x00, 0xc8, 0x43, // of stiffness 400.0
		0x00, 0x00, 0x00, 0x3f, // and damping ratio 0.5
		0x00, 0x00, 0x00, 0x00,
		2,                      // content that scrolls at the end
		1, 0, 0, 0,             // one value it presses
		6, 0, 0, 0,             // value 6
		1,                      // a velocity threshold
		0x00, 0x00, 0xfa, 0x42, // of 125.0
		0,                      // no positional threshold
		1,                      // and a coast
		0x00, 0x00, 0x00, 0x40, // with friction 2.0
		1,                      // that starts after a long press
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Drag(Some(Drag { kind: Position, axis: Vertical, \
		 value: ValueId(5), min: 0.0, max: 1.0, travel_unit: OwnSize, travel: -1.0, snap_points: \
		 [0.0, 1.0], settle: Timing { kind: Spring, duration: 0.0, x1: 0.0, y1: 0.0, x2: 0.0, y2: \
		 0.0, stiffness: 400.0, damping_ratio: 0.5, delay: 0.0 }, scrolls_content_at: End, presses: \
		 [ValueId(6)], velocity_threshold: Some(125.0), positional_threshold: None, coast: \
		 Some(2.0), after_long_press: true })))] }"
	]);
}

#[test]
fn a_drag_across_another_has_a_prop_of_its_own() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::DragAcross(None))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		93, 0, 0, // DragAcross, none
		0, 0,
	]);
}

#[test]
fn a_pinch_names_the_values_it_moves_the_bounds_of_its_scale_and_pan_and_how_its_pan_coasts() {
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	let pinch = Pinch {
		scale: Some(ValueId(5)),
		min_scale: 1.,
		max_scale: 8.,
		rotation: None,
		pan_x: Some(ValueId(6)),
		pan_y: Some(ValueId(7)),
		min_pan_x: -100.,
		max_pan_x: 100.,
		min_pan_y: f32::NEG_INFINITY,
		max_pan_y: f32::INFINITY,
		coast: Some(2.),
	};
	writer.set_props(NodeId(3), [PropChange::Set(Prop::Pinch(Some(pinch)))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		97, 0, 1,               // Pinch
		1, 5, 0, 0, 0,          // scales value 5
		0x00, 0x00, 0x80, 0x3f, // from 1.0
		0x00, 0x00, 0x00, 0x41, // to 8.0
		0,                      // rotates none
		1, 6, 0, 0, 0,          // pans value 6 across
		1, 7, 0, 0, 0,          // and value 7 down
		0x00, 0x00, 0xc8, 0xc2, // across from -100.0
		0x00, 0x00, 0xc8, 0x42, // to 100.0
		0x00, 0x00, 0x80, 0xff, // down from -inf
		0x00, 0x00, 0x80, 0x7f, // to inf
		1, 0x00, 0x00, 0x00, 0x40, // coasting with twice the friction
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(Pinch(Some(Pinch { scale: Some(ValueId(5)), \
		 min_scale: 1.0, max_scale: 8.0, rotation: None, pan_x: Some(ValueId(6)), pan_y: \
		 Some(ValueId(7)), min_pan_x: -100.0, max_pan_x: 100.0, min_pan_y: -inf, max_pan_y: inf, \
		 coast: Some(2.0) })))] }"
	]);
}

fn stops<'a>(stops: impl IntoIterator<Item = (f32, Prop<'a>)>) -> MappingBuf {
	let mut stops = stops.into_iter();
	let (input, output) = stops.next().expect("a binding has a stop");
	let mut buf = StopsBuf::new(input, output);
	for (input, output) in stops {
		buf.push(input, output);
	}
	MappingBuf::Stops(buf)
}

fn bind(value: u32, mapping: &MappingBuf) -> PropChange<'_> {
	PropChange::Bind(Binding {
		value: ValueId(value),
		mapping: mapping.as_mapping(),
	})
}

#[test]
fn a_binding_is_the_prop_id_with_the_bind_bit_the_value_and_its_stops() {
	let opacity = stops([(0.0, Prop::Opacity(1.0)), (2.0, Prop::Opacity(0.0))]);
	let translation = stops([
		(-1.0, Prop::TranslateY(DefiniteLength::Fraction(1.0))),
		(0.0, Prop::TranslateY(DefiniteLength::Fraction(0.0))),
	]);
	let color = stops([(0.0, Prop::Background(Rgba(0x1122_33ff)))]);
	let hidden = MappingBuf::HiddenAt(1.0);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		bind(7, &color),
		bind(7, &opacity),
		bind(8, &hidden),
		bind(7, &translation),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		10, 0x40, 7, 0, 0, 0, 1, 0, 0, 0,             // Background bound to 7, one stop
		0x00, 0x00, 0x00, 0x00, 0xff, 0x33, 0x22, 0x11,
		67, 0x40, 7, 0, 0, 0, 2, 0, 0, 0,             // Opacity bound to 7, two stops
		0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3f, // 1.0 at 0.0
		0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, // 0.0 at 2.0
		69, 0x40, 8, 0, 0, 0, 0x00, 0x00, 0x80, 0x3f, // Hidden while 8 is at 1.0
		206, 0x40, 7, 0, 0, 0, 2, 0, 0, 0,            // TranslateY bound to 7, two stops
		0x00, 0x00, 0x80, 0xbf, 2, 0x00, 0x00, 0x80, 0x3f, // Fraction(1.0) at -1.0
		0x00, 0x00, 0x00, 0x00, 2, 0x00, 0x00, 0x00, 0x00, // Fraction(0.0) at 0.0
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), ["SetProps { node: NodeId(3), props: [\
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, Background(Rgba(0x112233ff)))]) }), \
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, Opacity(1.0)), (2.0, Opacity(0.0))]) }), \
		 Bind(Binding { value: ValueId(8), mapping: HiddenAt(1.0) }), \
		 Bind(Binding { value: ValueId(7), mapping: Stops([(-1.0, TranslateY(Fraction(1.0))), \
		 (0.0, TranslateY(Fraction(0.0)))]) })] }"]);
	let batch = Batch::parse(&bytes).expect("the test wrote a well-formed batch");
	let Some(Op::SetProps { props, .. }) = batch.ops().next() else {
		panic!("the batch binds props");
	};
	let bound: Vec<PropId> = props
		.map(|change| match change {
			PropChange::Bind(binding) => binding.prop(),
			other => panic!("the op binds every prop, but it has {other:?}"),
		})
		.collect();
	assert_eq!(bound, [
		PropId::Background,
		PropId::Opacity,
		PropId::Hidden,
		PropId::TranslateY
	]);
}

#[test]
fn a_layout_prop_is_bound_through_stops_of_lengths() {
	let width = stops([
		(0.0, Prop::Width(Length::Dp(0.0))),
		(1.0, Prop::Width(Length::Fraction(0.5))),
	]);
	let padding = stops([(0.0, Prop::PaddingTop(DefiniteLength::Dp(8.0)))]);
	let margin = stops([(0.0, Prop::MarginLeft(Length::Dp(-1.0)))]);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [
		bind(7, &width),
		bind(7, &padding),
		bind(7, &margin),
	]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		4, 0x40, 7, 0, 0, 0, 2, 0, 0, 0,                   // Width bound to 7, two stops
		0x00, 0x00, 0x00, 0x00, 1, 0x00, 0x00, 0x00, 0x00, // Dp(0.0) at 0.0
		0x00, 0x00, 0x80, 0x3f, 2, 0x00, 0x00, 0x00, 0x3f, // Fraction(0.5) at 1.0
		6, 0x40, 7, 0, 0, 0, 1, 0, 0, 0,                   // PaddingTop bound to 7, one stop
		0x00, 0x00, 0x00, 0x00, 1, 0x00, 0x00, 0x00, 0x41, // Dp(8.0) at 0.0
		43, 0x40, 7, 0, 0, 0, 1, 0, 0, 0,                  // MarginLeft bound to 7, one stop
		0x00, 0x00, 0x00, 0x00, 1, 0x00, 0x00, 0x80, 0xbf, // Dp(-1.0) at 0.0
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), ["SetProps { node: NodeId(3), props: [\
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, Width(Dp(0.0))), \
		 (1.0, Width(Fraction(0.5)))]) }), \
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, PaddingTop(Dp(8.0)))]) }), \
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, MarginLeft(Dp(-1.0)))]) })] }"]);
}

/// The ops of a `SetProps` of node 3 that has the one entry `entry`.
fn set_props(entry: &[u8]) -> Vec<u8> {
	[&[3, 3, 0, 0, 0][..], entry, &[0, 0]].concat()
}

#[test]
fn an_entry_that_is_both_a_reset_and_a_binding_is_rejected() {
	let ops = set_props(&[67, 0xc0, 7, 0, 0, 0, 0x00, 0x00, 0x80, 0x3f]);
	assert_eq!(parse_error(HEADER_BYTES, &ops), DecodeError {
		offset: 12 + 5,
		kind: DecodeErrorKind::UnknownCode {
			type_name: "PropChange",
			code: 0xc043,
		},
	});
}

#[test]
fn a_binding_of_a_prop_that_no_value_drives_is_rejected() {
	// No transition moves FlexGrow, so no value drives it.
	let ops = set_props(&[
		3, 0x40, 7, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80, 0x3f,
	]);
	assert_eq!(parse_error(HEADER_BYTES, &ops), DecodeError {
		offset: 12 + 5,
		kind: DecodeErrorKind::UnknownCode {
			type_name: "PropChange",
			code: 0x4003,
		},
	});
}

#[test]
fn stops_that_no_engine_writes_are_rejected() {
	let malformed = |stops: &[u8]| {
		let entry = [&[67, 0x40, 7, 0, 0, 0][..], stops].concat();
		parse_error(HEADER_BYTES, &set_props(&entry))
	};
	let stops_malformed = DecodeError {
		offset: 12 + 5 + 6,
		kind: DecodeErrorKind::Malformed { type_name: "Stops" },
	};
	let one = 1.0_f32.to_le_bytes();
	let nan = f32::NAN.to_le_bytes();
	assert_eq!(malformed(&[0, 0, 0, 0]), stops_malformed, "no stops");
	assert_eq!(
		malformed(&[[2, 0, 0, 0], one, one, one, one].concat()),
		stops_malformed,
		"two stops at one number"
	);
	assert_eq!(
		malformed(&[[1, 0, 0, 0], nan, one].concat()),
		stops_malformed,
		"a stop at no number"
	);
	let translations = [
		&[206, 0x40, 7, 0, 0, 0, 2, 0, 0, 0][..],
		&[0, 0, 0, 0, 1, 0, 0, 0x80, 0x3f],
		&[0, 0, 0x80, 0x3f, 2, 0, 0, 0x80, 0x3f],
	]
	.concat();
	assert_eq!(
		parse_error(HEADER_BYTES, &set_props(&translations)),
		stops_malformed,
		"a length in dp and then a fraction"
	);
	let widths = [
		&[4, 0x40, 7, 0, 0, 0, 2, 0, 0, 0][..],
		&[0, 0, 0, 0, 2, 0, 0, 0x80, 0x3f],
		&[0, 0, 0x80, 0x3f, 1, 0, 0, 0x80, 0x3f],
	]
	.concat();
	assert_eq!(
		parse_error(HEADER_BYTES, &set_props(&widths)),
		stops_malformed,
		"a width as a fraction and then in dp"
	);
	let auto = [&[5, 0x40, 7, 0, 0, 0, 1, 0, 0, 0][..], &[0, 0, 0, 0, 0]].concat();
	assert_eq!(
		parse_error(HEADER_BYTES, &set_props(&auto)),
		stops_malformed,
		"an auto height"
	);
	let hidden_at_nan = [&[69, 0x40, 7, 0, 0, 0][..], &nan].concat();
	assert_eq!(
		parse_error(HEADER_BYTES, &set_props(&hidden_at_nan)),
		DecodeError {
			offset: 12 + 5 + 6,
			kind: DecodeErrorKind::Malformed {
				type_name: "HiddenAt"
			},
		}
	);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn stops_are_built_in_order() {
	let mut stops = StopsBuf::new(1.0, Prop::Opacity(1.0));
	stops.push(1.0, Prop::Opacity(0.0));
}

#[test]
#[should_panic = "every stop is of one prop"]
fn stops_are_built_of_one_prop() {
	let mut stops = StopsBuf::new(0.0, Prop::Opacity(1.0));
	stops.push(1.0, Prop::ScaleX(1.0));
}

/// For each length prop, a stop in another unit than the stops before it panics with "every stop
/// of {prop:?} is in one unit".
mod stops_are_built_in_one_unit {
	use gpui_android_wire::{DefiniteLength, Length, Prop, StopsBuf};

	macro_rules! panics {
		($($test:ident: $message:literal, $prop:ident($unit:ident);)*) => {$(
			#[test]
			#[should_panic(expected = $message)]
			fn $test() {
				let mut stops = StopsBuf::new(0.0, Prop::$prop($unit::Dp(0.0)));
				stops.push(1.0, Prop::$prop($unit::Dp(8.0)));
				stops.push(2.0, Prop::$prop($unit::Fraction(1.0)));
			}
		)*};
	}

	panics! {
		width: "every stop of Width is in one unit", Width(Length);
		height: "every stop of Height is in one unit", Height(Length);
		margin_top: "every stop of MarginTop is in one unit", MarginTop(Length);
		margin_right: "every stop of MarginRight is in one unit", MarginRight(Length);
		margin_bottom: "every stop of MarginBottom is in one unit", MarginBottom(Length);
		margin_left: "every stop of MarginLeft is in one unit", MarginLeft(Length);
		padding_top: "every stop of PaddingTop is in one unit", PaddingTop(DefiniteLength);
		padding_right: "every stop of PaddingRight is in one unit", PaddingRight(DefiniteLength);
		padding_bottom: "every stop of PaddingBottom is in one unit", PaddingBottom(DefiniteLength);
		padding_left: "every stop of PaddingLeft is in one unit", PaddingLeft(DefiniteLength);
		column_gap: "every stop of ColumnGap is in one unit", ColumnGap(DefiniteLength);
		row_gap: "every stop of RowGap is in one unit", RowGap(DefiniteLength);
		translate_x: "every stop of TranslateX is in one unit", TranslateX(DefiniteLength);
		translate_y: "every stop of TranslateY is in one unit", TranslateY(DefiniteLength);
	}
}

#[test]
fn a_value_drives_each_corner_radius_through_stops() {
	let corners: [fn(f32) -> Prop<'static>; 4] = [
		Prop::TopLeftRadius,
		Prop::TopRightRadius,
		Prop::BottomRightRadius,
		Prop::BottomLeftRadius,
	];
	let radii = corners.map(|radius| stops([(0.0, radius(0.0)), (1.0, radius(8.0))]));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), radii.iter().map(|radius| bind(7, radius)));
	assert_eq!(debug_ops(&writer.finish()), [
		"SetProps { node: NodeId(3), props: [Bind(Binding { value: ValueId(7), mapping: \
		 Stops([(0.0, TopLeftRadius(0.0)), (1.0, TopLeftRadius(8.0))]) }), Bind(Binding { value: \
		 ValueId(7), mapping: Stops([(0.0, TopRightRadius(0.0)), (1.0, TopRightRadius(8.0))]) }), \
		 Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, BottomRightRadius(0.0)), (1.0, \
		 BottomRightRadius(8.0))]) }), Bind(Binding { value: ValueId(7), mapping: Stops([(0.0, \
		 BottomLeftRadius(0.0)), (1.0, BottomLeftRadius(8.0))]) })] }"
	]);
}

#[test]
fn a_length_of_0_is_a_stop_in_either_unit() {
	let slide = stops([
		(0.0, Prop::TranslateY(DefiniteLength::Dp(0.0))),
		(1.0, Prop::TranslateY(DefiniteLength::Fraction(1.0))),
		(2.0, Prop::TranslateY(DefiniteLength::Dp(0.0))),
	]);
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [bind(7, &slide)]);
	assert_eq!(debug_ops(&writer.finish()), [
		"SetProps { node: NodeId(3), props: [Bind(Binding { value: ValueId(7), mapping: \
		 Stops([(0.0, TranslateY(Dp(0.0))), (1.0, TranslateY(Fraction(1.0))), \
		 (2.0, TranslateY(Dp(0.0)))]) })] }"
	]);
}

#[test]
#[should_panic = "every stop of Height is in one unit, and none is auto"]
fn stops_are_built_of_lengths_that_are_not_auto() {
	let _ = StopsBuf::new(0.0, Prop::Height(Length::Auto));
}

#[test]
#[should_panic = "no value drives FlexGrow through stops"]
fn stops_are_built_only_for_a_prop_that_a_value_drives() {
	let _ = StopsBuf::new(0.0, Prop::FlexGrow(1.0));
}

#[test]
fn stops_read_back_as_they_were_built() {
	let MappingBuf::Stops(stops) = stops([
		(0.0, Prop::BorderColor(Rgba(0x0000_00ff))),
		(0.5, Prop::BorderColor(Rgba(0xffff_ffff))),
	]) else {
		unreachable!("`stops` builds stops")
	};
	let mapping = MappingBuf::Stops(stops.clone());
	assert_eq!(mapping.as_mapping(), Mapping::Stops(stops.as_stops()));
	assert_eq!(stops.as_stops().prop(), PropId::BorderColor);
	assert_eq!(stops.as_stops().iter().collect::<Vec<_>>(), [
		(0.0, Prop::BorderColor(Rgba(0x0000_00ff))),
		(0.5, Prop::BorderColor(Rgba(0xffff_ffff))),
	]);
}

const LINEAR: Easing = Easing {
	x1: 0.0,
	y1: 0.0,
	x2: 1.0,
	y2: 1.0,
};

/// An interval from `from` to `to` that ends at `end`, along `LINEAR`.
fn interval<'list>(
	from: &'list DisplayListBuf, to: &'list DisplayListBuf, end: f32,
) -> Interval<'list> {
	Interval {
		easing: LINEAR,
		from: from.as_list(),
		to: to.as_list(),
		end,
	}
}

#[test]
fn drawings_are_no_second_value_their_number_of_stops_the_first_one_and_each_interval_with_its_lists()
 {
	let blank = DisplayListBuf::new(10.0, 20.0);
	let drawings = MappingBuf::Drawings(DrawingsBuf::new(0.0, interval(&blank, &blank, 1.0)));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [bind(7, &drawings)]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		0x62, 0x42, 7, 0, 0, 0,                         // DisplayList bound to 7
		0, 2, 0, 0, 0,                                  // and no other value, two stops
		0x00, 0x00, 0x00, 0x00,                         // the first at 0.0
		0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // its easing
		0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x80, 0x3f,
		0x00, 0x00, 0x20, 0x41, 0x00, 0x00, 0xa0, 0x41, // a list 10 by 20 of no commands
		0, 0, 0, 0, 0, 0, 0, 0,
		0x00, 0x00, 0x20, 0x41, 0x00, 0x00, 0xa0, 0x41, // and another
		0, 0, 0, 0, 0, 0, 0, 0,
		0x00, 0x00, 0x80, 0x3f,                         // the second stop at 1.0
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), ["SetProps { node: NodeId(3), props: [\
		 Bind(Binding { value: ValueId(7), mapping: Drawings(Drawings { start: 0.0, intervals: \
		 [Interval { easing: Easing { x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 }, \
		 from: DisplayList { width: 10.0, height: 20.0, commands: [] }, \
		 to: DisplayList { width: 10.0, height: 20.0, commands: [] }, end: 1.0 }] }) })] }"]);
}

#[test]
fn drawings_read_back_as_they_were_built() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let mut dot = DisplayListBuf::new(10.0, 10.0);
	dot.fill(FillRule::NonZero, Brush::Solid(Rgba(0x0000_00ff)), &[
		Segment::MoveTo { x: 5.0, y: 5.0 },
	]);
	let mut drawings = DrawingsBuf::new(-1.0, interval(&blank, &dot, 0.5));
	let eased = Interval {
		easing: Easing {
			x1: 0.42,
			y1: -0.5,
			x2: 0.58,
			y2: 1.5,
		},
		..interval(&dot, &blank, 2.0)
	};
	drawings.push(eased);
	let mapping = MappingBuf::Drawings(drawings.clone());
	assert_eq!(
		mapping.as_mapping(),
		Mapping::Drawings(drawings.as_drawings())
	);
	assert_eq!(drawings.as_drawings().start(), -1.0);
	assert_eq!(drawings.as_drawings().intervals().collect::<Vec<_>>(), [
		interval(&blank, &dot, 0.5),
		eased,
	]);
}

#[test]
fn drawings_that_no_engine_writes_are_rejected() {
	let malformed = |drawings: &[u8]| {
		let entry = [&[0x62, 0x42, 7, 0, 0, 0, 0][..], drawings].concat();
		parse_error(HEADER_BYTES, &set_props(&entry))
	};
	let drawings_malformed = DecodeError {
		offset: 12 + 5 + 7,
		kind: DecodeErrorKind::Malformed {
			type_name: "Drawings",
		},
	};
	let float = |number: f32| number.to_le_bytes();
	let list = |width: f32, height: f32| [float(width), float(height), [0; 4], [0; 4]].concat();
	let easing = |x1: f32, y1: f32, x2: f32, y2: f32| [x1, y1, x2, y2].map(float).concat();
	let linear = easing(0.0, 0.0, 1.0, 1.0);
	let square = list(10.0, 10.0);
	let from_square =
		|easing: &[u8], to: &[u8], end: f32| [easing, &square, to, &float(end)].concat();
	let drawings = |start: f32, intervals: &[Vec<u8>]| {
		let count = u32::try_from(intervals.len() + 1).expect("a test's drawings have few stops");
		[&count.to_le_bytes()[..], &float(start), &intervals.concat()].concat()
	};
	for (bytes, case) in [
		(drawings(0.0, &[]), "one stop"),
		(
			drawings(f32::NEG_INFINITY, &[from_square(&linear, &square, 1.0)]),
			"a first stop that is not finite",
		),
		(
			drawings(0.0, &[from_square(&linear, &square, f32::INFINITY)]),
			"a stop that is not finite",
		),
		(
			drawings(0.0, &[from_square(&linear, &square, 0.0)]),
			"two stops at one number",
		),
		(
			drawings(0.0, &[
				from_square(&linear, &square, 2.0),
				from_square(&linear, &square, 1.0),
			]),
			"a third stop below the second",
		),
		(
			drawings(0.0, &[from_square(&linear, &list(20.0, 10.0), 1.0)]),
			"lists of two widths",
		),
		(
			drawings(0.0, &[from_square(&linear, &list(10.0, 20.0), 1.0)]),
			"lists of two heights",
		),
	] {
		assert_eq!(malformed(&bytes), drawings_malformed, "{case}");
	}
	for (curve, case) in [
		(easing(1.5, 0.0, 1.0, 1.0), "first x is past 1"),
		(easing(-0.5, 0.0, 1.0, 1.0), "first x is below 0"),
		(easing(0.0, 0.0, 1.5, 1.0), "second x is past 1"),
		(
			easing(0.0, f32::INFINITY, 1.0, 1.0),
			"first y is not finite",
		),
		(
			easing(0.0, 0.0, 1.0, f32::INFINITY),
			"second y is not finite",
		),
	] {
		let bytes = drawings(0.0, &[from_square(&curve, &square, 1.0)]);
		assert_eq!(
			malformed(&bytes),
			drawings_malformed,
			"an easing whose {case}"
		);
	}
	let well_formed = drawings(0.0, &[from_square(&linear, &square, 1.0)]);
	assert_eq!(
		Batch::parse(
			&[
				&HEADER_BYTES[..],
				&set_props(&[&[0x62, 0x42, 7, 0, 0, 0, 0][..], &well_formed].concat())
			]
			.concat()
		)
		.map(|batch| batch.ops().count()),
		Ok(1),
		"the same drawings, but well formed"
	);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn drawings_are_built_in_order() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let mut drawings = DrawingsBuf::new(0.0, interval(&blank, &blank, 1.0));
	drawings.push(interval(&blank, &blank, 1.0));
}

#[test]
#[should_panic = "every list of a canvas's drawings is recorded for one size"]
fn drawings_are_built_for_one_size() {
	let small = DisplayListBuf::new(10.0, 10.0);
	let large = DisplayListBuf::new(20.0, 10.0);
	let mut drawings = DrawingsBuf::new(0.0, interval(&small, &small, 1.0));
	drawings.push(interval(&small, &large, 2.0));
}

#[test]
#[should_panic = "a stop's number is finite"]
fn drawings_start_at_a_finite_number() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let _ = DrawingsBuf::new(f32::NEG_INFINITY, interval(&blank, &blank, 1.0));
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn the_first_interval_of_drawings_ends_above_their_start() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let _ = DrawingsBuf::new(1.0, interval(&blank, &blank, 0.5));
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn drawings_end_at_a_finite_number() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let _ = DrawingsBuf::new(0.0, interval(&blank, &blank, f32::INFINITY));
}

#[test]
#[should_panic = "each x of an easing is from 0 to 1, and each y is finite"]
fn drawings_are_built_with_easings_that_are_curves() {
	let blank = DisplayListBuf::new(10.0, 10.0);
	let _ = DrawingsBuf::new(0.0, Interval {
		easing: Easing { x1: 1.5, ..LINEAR },
		..interval(&blank, &blank, 1.0)
	});
}

/// Stops at `numbers`, each interval between neighbors along `LINEAR`.
fn grid_stops(numbers: &[f32]) -> GridStopsBuf {
	let mut stops = GridStopsBuf::new(numbers[0]);
	for &number in &numbers[1..] {
		stops.push(LINEAR, number);
	}
	stops
}

#[test]
fn a_drawing_grid_is_its_second_value_its_stops_along_and_across_and_each_cell_s_corners() {
	let blank = || DisplayListBuf::new(10.0, 20.0);
	let grid = MappingBuf::DrawingGrid(DrawingGridBuf::new(
		ValueId(9),
		&grid_stops(&[0.0, 1.0]),
		&grid_stops(&[-1.0, 1.0]),
		[[blank(), blank(), blank(), blank()]],
	));
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [bind(7, &grid)]);
	let bytes = writer.finish();
	let list = [
		0x00, 0x00, 0x20, 0x41, 0x00, 0x00, 0xa0, 0x41, 0, 0, 0, 0, 0, 0, 0, 0,
	];
	#[rustfmt::skip]
	let entry = [
		0x62, 0x42, 7, 0, 0, 0,                         // DisplayList bound to 7
		1, 9, 0, 0, 0,                                  // and to 9 across it
		2, 0, 0, 0,                                     // two stops along
		0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3f, // at 0.0 and 1.0
		0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // with an easing between them
		0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x80, 0x3f,
		2, 0, 0, 0,                                     // two stops across
		0x00, 0x00, 0x80, 0xbf, 0x00, 0x00, 0x80, 0x3f, // at -1.0 and 1.0
		0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // with an easing between them
		0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x80, 0x3f,
	];
	let corners = list.repeat(4);
	assert_eq!(
		bytes[HEADER_BYTES.len()..],
		[&[3, 3, 0, 0, 0][..], &entry, &corners, &[0, 0]].concat()
	);
	let blank_list = "DisplayList { width: 10.0, height: 20.0, commands: [] }";
	let linear = "Easing { x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 }";
	assert_eq!(debug_ops(&bytes), [format!(
		"SetProps {{ node: NodeId(3), props: [Bind(Binding {{ value: ValueId(7), mapping: \
		 DrawingGrid(DrawingGrid {{ across: ValueId(9), \
		 along_stops: GridStops {{ numbers: [0.0, 1.0], easings: [{linear}] }}, \
		 across_stops: GridStops {{ numbers: [-1.0, 1.0], easings: [{linear}] }}, \
		 cells: [[{blank_list}, {blank_list}, {blank_list}, {blank_list}]] }}) }})] }}"
	)]);
}

#[test]
fn a_drawing_grid_reads_back_as_it_was_built() {
	let list = |x: f32| {
		let mut list = DisplayListBuf::new(10.0, 10.0);
		list.fill(FillRule::NonZero, Brush::Solid(Rgba(0x0000_00ff)), &[
			Segment::MoveTo { x, y: 5.0 },
		]);
		list
	};
	let mut along = grid_stops(&[0.0, 1.0]);
	let eased = Easing {
		x1: 0.42,
		y1: -0.5,
		x2: 0.58,
		y2: 1.5,
	};
	along.push(eased, 3.0);
	let across = grid_stops(&[2.0, 4.0]);
	let cells = [[list(1.0), list(2.0), list(3.0), list(4.0)], [
		list(5.0),
		list(6.0),
		list(7.0),
		list(8.0),
	]];
	let grid = DrawingGridBuf::new(ValueId(9), &along, &across, cells.clone());
	let read = grid.as_grid();
	assert_eq!(read.across, ValueId(9));
	assert_eq!(read.along_stops().numbers().collect::<Vec<_>>(), [
		0.0, 1.0, 3.0
	]);
	assert_eq!(read.along_stops().easings().collect::<Vec<_>>(), [
		LINEAR, eased
	]);
	assert_eq!(read.across_stops().numbers().collect::<Vec<_>>(), [
		2.0, 4.0
	]);
	assert_eq!(read.across_stops().easings().collect::<Vec<_>>(), [LINEAR]);
	assert_eq!(
		read.cells().collect::<Vec<_>>(),
		cells
			.iter()
			.map(|cell| cell.each_ref().map(DisplayListBuf::as_list))
			.collect::<Vec<_>>()
	);
	assert_eq!(
		MappingBuf::DrawingGrid(grid.clone()).as_mapping(),
		Mapping::DrawingGrid(read)
	);
}

#[test]
fn drawing_grids_that_no_engine_writes_are_rejected() {
	let float = |number: f32| number.to_le_bytes();
	let stops = |numbers: &[f32], easing: &[u8]| {
		let count = u32::try_from(numbers.len()).expect("a test's grid has few stops");
		let easings = easing.repeat(numbers.len().saturating_sub(1));
		[
			&count.to_le_bytes()[..],
			&numbers
				.iter()
				.flat_map(|&number| float(number))
				.collect::<Vec<_>>(),
			&easings,
		]
		.concat()
	};
	let list = |width: f32| [float(width), float(10.0), [0; 4], [0; 4]].concat();
	let linear = [0.0_f32, 0.0, 1.0, 1.0].map(float).concat();
	let grid = |along: &[u8], across: &[u8], lists: &[Vec<u8>]| {
		[
			&[0x62, 0x42, 7, 0, 0, 0, 1, 9, 0, 0, 0][..],
			along,
			across,
			&lists.concat(),
		]
		.concat()
	};
	let square = list(10.0);
	let corners = vec![square.clone(); 4];
	let grid_malformed = DecodeError {
		offset: 12 + 5 + 11,
		kind: DecodeErrorKind::Malformed {
			type_name: "DrawingGrid",
		},
	};
	let two = stops(&[0.0, 1.0], &linear);
	for (entry, case) in [
		(grid(&stops(&[0.0], &linear), &two, &[]), "one stop along"),
		(grid(&two, &stops(&[0.0], &linear), &[]), "one stop across"),
		(
			grid(&stops(&[1.0, 0.0], &linear), &two, &corners),
			"stops along out of order",
		),
		(
			grid(&two, &stops(&[0.0, f32::INFINITY], &linear), &corners),
			"a stop that is not finite",
		),
		(
			grid(
				&stops(&[0.0, 1.0], &[1.5_f32, 0.0, 1.0, 1.0].map(float).concat()),
				&two,
				&corners,
			),
			"an easing that is not a curve",
		),
		(
			grid(&two, &two, &[
				square.clone(),
				square.clone(),
				square,
				list(20.0),
			]),
			"lists of two sizes",
		),
	] {
		assert_eq!(
			parse_error(HEADER_BYTES, &set_props(&entry)),
			grid_malformed,
			"{case}"
		);
	}
	assert_eq!(
		parse_error(HEADER_BYTES, &set_props(&grid(&two, &two, &corners[..3]))).kind,
		DecodeErrorKind::Truncated,
		"a cell with three corners"
	);
	assert_eq!(
		Batch::parse(&[&HEADER_BYTES[..], &set_props(&grid(&two, &two, &corners))].concat())
			.map(|batch| batch.ops().count()),
		Ok(1),
		"the same grid, but well formed"
	);
}

#[test]
#[should_panic = "a grid has a cell between each two neighboring stops along and each two across"]
fn a_drawing_grid_is_built_with_a_cell_for_each_pair_of_intervals() {
	let blank = || DisplayListBuf::new(10.0, 10.0);
	let _ = DrawingGridBuf::new(
		ValueId(9),
		&grid_stops(&[0.0, 1.0, 2.0]),
		&grid_stops(&[0.0, 1.0]),
		[[blank(), blank(), blank(), blank()]],
	);
}

#[test]
#[should_panic = "every list of a canvas's drawings is recorded for one size"]
fn a_drawing_grid_is_built_for_one_size() {
	let list = |width: f32| DisplayListBuf::new(width, 10.0);
	let _ = DrawingGridBuf::new(
		ValueId(9),
		&grid_stops(&[0.0, 1.0]),
		&grid_stops(&[0.0, 1.0]),
		[[list(10.0), list(10.0), list(10.0), list(20.0)]],
	);
}

#[test]
#[should_panic = "each stop's number is finite and above the one before"]
fn grid_stops_are_built_in_order() {
	let _ = grid_stops(&[0.0, 1.0, 1.0]);
}

#[test]
fn an_svg_path_is_its_view_box_and_path_data() {
	let path = SvgPath {
		min_x: 0.0,
		min_y: -960.0,
		width: 960.0,
		height: 960.0,
		data: "M0 0Z",
	};
	let mut writer = BatchWriter::new(Vec::new(), HEADER);
	writer.set_props(NodeId(3), [PropChange::Set(Prop::SvgPath(Some(path)))]);
	let bytes = writer.finish();
	#[rustfmt::skip]
	assert_eq!(bytes[HEADER_BYTES.len()..], [
		3, 3, 0, 0, 0,
		35, 0, 1,
		0x00, 0x00, 0x00, 0x00, // min_x = 0.0
		0x00, 0x00, 0x70, 0xc4, // min_y = -960.0
		0x00, 0x00, 0x70, 0x44, // width = 960.0
		0x00, 0x00, 0x70, 0x44, // height = 960.0
		5, 0, 0, 0, b'M', b'0', b' ', b'0', b'Z',
		0, 0,
	]);
	assert_eq!(debug_ops(&bytes), [
		"SetProps { node: NodeId(3), props: [Set(SvgPath(Some(SvgPath { min_x: 0.0, min_y: -960.0, width: 960.0, height: 960.0, data: \"M0 0Z\" })))] }"
	]);
}
