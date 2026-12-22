use gpui_android_wire::{
	AnchorAlign, AnimatedProp, AnimatedValuesBuf, AttachmentId, Axis, Batch, BatchReader, BatchSeq,
	BatchWriter, Binding, BlendMode, BoxShadow, BoxShadowsBuf, Brush, BrushArea, BrushCircle,
	BrushGradient, ClipRect, ColorMatrix, ColorStop, ColorStopsBuf, CommandRect, ContentScroll,
	Display, DisplayListBuf, Drag, DragKind, DrawingGridBuf, DrawingsBuf, Easing, FillRule,
	FlexDirection, FrameId, FrameLength, FrameLengthsBuf, FrameQuantity, GridPlacement,
	GridStopsBuf, Header, ImageLayer, ImageLayersBuf, ImageRect, ImageStack, InlineAlignment,
	InlineImage, Interval, Length, LineCap, LineJoin, Mapping, NodeId, NodeKind, ObjectFit,
	OutlineBuf, Pinch, Prop, PropChange, PropHeader, PropId, Quad, RadialShape, RadialSize, Repeat,
	RevealAt, Rgba, RowIndicesBuf, Segment, SnapPointsBuf, SourceRect, StopOffsets, StopsBuf,
	StreamOp, Stroke, SystemBarIcons, TextLine, TextRange, TextRangesBuf, TextRun, TextRunsBuf,
	TextShadow, TextShadowsBuf, TileMode, Timing, TimingKind, Transform, Transition,
	TransitionsBuf, TravelUnit, ValueId, ValueIdsBuf, ValueRange, ValueSource,
};

fn header() -> Header {
	Header {
		attachment: AttachmentId(7),
		seq: BatchSeq(42),
	}
}

fn sample_timing() -> Timing {
	Timing {
		kind: TimingKind::Tween,
		duration: 250.,
		x1: 0.2,
		y1: 0.0,
		x2: 0.8,
		y2: 1.0,
		stiffness: 0.,
		damping_ratio: 0.,
		delay: 0.0,
	}
}

fn sample_display_list() -> DisplayListBuf {
	let mut dl = DisplayListBuf::new(120., 60.);
	let segs = [
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 100., y: 0. },
		Segment::QuadTo {
			control_x: 110.,
			control_y: 30.,
			x: 100.,
			y: 60.,
		},
		Segment::CubicTo {
			control_a_x: 70.,
			control_a_y: 60.,
			control_b_x: 30.,
			control_b_y: 60.,
			x: 0.,
			y: 60.,
		},
		Segment::Close,
	];
	dl.clip(&ClipRect {
		x: 0.,
		y: 0.,
		width: 120.,
		height: 60.,
	});
	dl.transform(&Transform {
		translate_x: 2.,
		translate_y: 3.,
		rotation: 15.,
		scale_x: 1.,
		scale_y: 1.,
		origin_x: 60.,
		origin_y: 30.,
	});
	dl.clip_path(FillRule::NonZero, &segs);
	dl.layer(0.5, None);
	dl.blend(BlendMode::Screen);
	add_brushed_fill_and_stroke(&mut dl, &segs);
	add_quad_text_image(&mut dl);
	dl.custom(
		&CommandRect {
			x: 2.,
			y: 4.,
			width: 30.,
			height: 10.,
		},
		&[0.5, 1.5],
		"wave",
		r#"{"crests":3}"#,
	);
	dl.end();
	dl.end();
	dl.end();
	dl.end();
	dl.end();
	dl
}

fn add_brushed_fill_and_stroke(dl: &mut DisplayListBuf, segs: &[Segment]) {
	let stops = |colors: [u32; 2]| {
		let mut stops = ColorStopsBuf::default();
		for (at, color) in [0., 1.].into_iter().zip(colors) {
			stops.push(&ColorStop {
				at,
				color: Rgba(color),
			});
		}
		stops
	};
	let linear = stops([0xff00_00ff, 0x00ff_00ff]);
	dl.fill(
		FillRule::EvenOdd,
		Brush::Linear {
			angle: 120.,
			gradient: BrushGradient {
				tile: TileMode::Clamp,
				stops: linear.as_records(),
				offsets: StopOffsets::NONE,
				area: Some(BrushArea {
					x: 0.,
					y: 0.,
					width: 100.,
					height: 60.,
				}),
			},
		},
		segs,
	);
	let radial = stops([0x0000_ffff, 0xffff_ffff]);
	dl.stroke(
		&Stroke {
			width: 2.,
			cap: LineCap::Round,
			join: LineJoin::Bevel,
			miter_limit: 4.,
			trim_start: 0.,
			trim_end: 1.,
			dash_phase: 0.,
		},
		&[4., 2.],
		Brush::Radial {
			circle: BrushCircle {
				center_x: 0.5,
				center_y: 0.5,
				radius: 0.5,
				shape: RadialShape::Circle,
				size: RadialSize::Box,
			},
			gradient: BrushGradient {
				tile: TileMode::Repeat,
				stops: radial.as_records(),
				offsets: StopOffsets::NONE,
				area: Some(BrushArea {
					x: 10.,
					y: 0.,
					width: 80.,
					height: 60.,
				}),
			},
		},
		segs,
	);
}

fn add_quad_text_image(dl: &mut DisplayListBuf) {
	dl.quad(&Quad {
		x: 1.,
		y: 2.,
		width: 50.,
		height: 20.,
		background: Rgba(0x1122_33ff),
		border_color: Rgba(0x4455_66ff),
		border_top_width: 1.,
		border_right_width: 1.,
		border_bottom_width: 1.,
		border_left_width: 1.,
		top_left_radius: 4.,
		top_right_radius: 4.,
		bottom_right_radius: 4.,
		bottom_left_radius: 4.,
	});
	dl.text(
		&TextLine {
			x: 4.,
			y: 16.,
			anchor: 0.,
			color: Rgba(0x0000_00ff),
			size: 14.,
			weight: 600.,
			italic: true,
			letter_spacing: 0.5,
			underline: true,
			strikethrough: false,
		},
		"Roboto",
		"café naïve",
	);
	dl.image(
		&ImageRect {
			x: 0.,
			y: 0.,
			width: 32.,
			height: 32.,
			top_left_radius: 0.,
			top_right_radius: 0.,
			bottom_right_radius: 0.,
			bottom_left_radius: 0.,
			fit: ObjectFit::Cover,
			grayscale: true,
		},
		"https://example.com/pic.png",
	);
}

fn sample_text_runs() -> TextRunsBuf {
	let mut color_stops = ColorStopsBuf::default();
	color_stops.push(&ColorStop {
		at: 0.,
		color: Rgba(0xff00_00ff),
	});
	color_stops.push(&ColorStop {
		at: 1.,
		color: Rgba(0x0000_ffff),
	});
	let mut text_shadows = TextShadowsBuf::default();
	text_shadows.push(&TextShadow {
		color: Rgba(0x0000_0088),
		offset_x: 1.,
		offset_y: 2.,
		blur: 3.,
	});
	let mut runs = TextRunsBuf::default();
	let mut layers = ImageLayersBuf::default();
	layers.push(&ImageLayer {
		source: "badge.png",
		width: Some(8.),
		height: 8.,
		background: Some(Rgba(0x1122_33ff)),
		across: AnchorAlign::End,
		down: AnchorAlign::Start,
		offset_x: 2.,
		offset_y: -2.,
	});
	let mut run = TextRun::new(0, 5);
	run.text_color = Some(Rgba(0x1122_33ff));
	run.font_family = Some("Inter");
	run.image = Some(InlineImage {
		source: "icon.png",
		width: Some(16.),
		height: 16.,
		font_scaled: true,
		background: Some(Rgba(0xffff_ffff)),
		overlay: false,
		alignment: InlineAlignment::Center,
		stack: Some(ImageStack {
			layers: layers.as_records(),
			fitted: true,
		}),
	});
	run.brush = Some(Brush::Linear {
		angle: 45.,
		gradient: BrushGradient {
			tile: TileMode::Clamp,
			stops: color_stops.as_records(),
			offsets: StopOffsets::NONE,
			area: None,
		},
	});
	run.shadows = text_shadows.as_records();
	runs.push(&run);
	runs
}

fn sample_drawing_grid(dl: &DisplayListBuf) -> DrawingGridBuf {
	let ease = Easing {
		x1: 0.,
		y1: 0.,
		x2: 1.,
		y2: 1.,
	};
	let mut along = GridStopsBuf::new(0.);
	along.push(ease, 1.);
	let mut across = GridStopsBuf::new(0.);
	across.push(ease, 1.);
	DrawingGridBuf::new(ValueId(2), &along, &across, [[
		dl.clone(),
		dl.clone(),
		dl.clone(),
		dl.clone(),
	]])
}

fn write_value_ops(writer: &mut BatchWriter) {
	writer.create_value(ValueId(1), 0., ValueSource::Free);
	writer.create_value(ValueId(2), 0., ValueSource::Looping {
		period: 1000.,
		repeat: Repeat::Reverse,
	});
	writer.create_value(ValueId(3), 0., ValueSource::ScrollOffset {
		axis: Axis::Vertical,
	});
	writer.create_value(ValueId(4), 0., ValueSource::ScrollMovement {
		axis: Axis::Horizontal,
		min: 0.,
		max: 100.,
	});
	writer.create_value(ValueId(5), 0., ValueSource::ScrollMovementToFrame {
		axis: Axis::Vertical,
		frame: FrameId(1),
		quantity: FrameQuantity::Height,
		scale: 1.,
		offset: 0.,
	});
	writer.create_value(ValueId(6), 0., ValueSource::Pressed {
		press: sample_timing(),
		release: sample_timing(),
	});
	writer.create_value(ValueId(7), 0., ValueSource::Back {
		settle: sample_timing(),
	});
	writer.set_value(ValueId(1), 0.5);
	writer.observe_value(ValueId(1), true);
	writer.animate_value(ValueId(1), 9, 1., sample_timing());
	writer.delete_value(ValueId(7));
}

fn write_complex_props(
	writer: &mut BatchWriter, dl: &DisplayListBuf, animated: &AnimatedValuesBuf,
) {
	let runs = sample_text_runs();
	let mut stops = ColorStopsBuf::default();
	for (at, color) in [(0., 0xff00_00ff), (1., 0x00ff_00ff)] {
		stops.push(&ColorStop {
			at,
			color: Rgba(color),
		});
	}
	let mut shadows = BoxShadowsBuf::default();
	shadows.push(&BoxShadow {
		color: Rgba(0x0000_0044),
		offset_x: 0.,
		offset_y: 2.,
		blur: 4.,
		spread: 1.,
	});
	let mut transitions = TransitionsBuf::default();
	transitions.push(&Transition {
		prop: PropId::Opacity,
		timing: sample_timing(),
	});
	let outline = OutlineBuf::new(24., 24., FillRule::NonZero, &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 24., y: 24. },
		Segment::Close,
	]);
	let mut rows = RowIndicesBuf::default();
	rows.push(&0);
	rows.push(&5);
	let mut ranges = TextRangesBuf::default();
	ranges.push(&TextRange { start: 0, end: 3 });
	let mut frame_lengths = FrameLengthsBuf::default();
	frame_lengths.push(&FrameLength {
		prop: PropId::Width,
		frame: FrameId(1),
		quantity: FrameQuantity::Width,
		scale: 1.,
		offset: 4.,
	});
	writer.set_props(NodeId(0), [
		PropChange::Set(Prop::Display(Display::Flex)),
		PropChange::Set(Prop::FlexDirection(FlexDirection::Column)),
		PropChange::Set(Prop::Width(Length::Dp(320.))),
		PropChange::Set(Prop::GridColumnStart(GridPlacement::Line(2))),
		PropChange::Set(Prop::GridRowEnd(GridPlacement::Span(3))),
		PropChange::Set(Prop::DisplayList(dl.as_list())),
		PropChange::Set(Prop::Text("hello world café")),
		PropChange::Set(Prop::TextRuns(runs.as_runs())),
		PropChange::Set(Prop::BoxShadows(shadows.as_records())),
		PropChange::Set(Prop::Transitions(transitions.as_records())),
		PropChange::Set(Prop::ClipShape(Some(outline.as_outline()))),
		PropChange::Set(Prop::MaskBrush(Some(Brush::Solid(Rgba(0x0000_00ff))))),
		PropChange::Set(Prop::Layer(true)),
		PropChange::Set(Prop::BlendMode(BlendMode::Multiply)),
		PropChange::Set(Prop::ColorMatrix(ColorMatrix::NONE)),
		PropChange::Set(Prop::BackgroundBrush(Some(Brush::Linear {
			angle: 90.,
			gradient: BrushGradient {
				tile: TileMode::Clamp,
				stops: stops.as_records(),
				offsets: StopOffsets::NONE,
				area: None,
			},
		}))),
		PropChange::Set(Prop::BorderBrush(Some(Brush::Solid(Rgba(0x00ff_00ff))))),
		PropChange::Set(Prop::ListStickyHeaders(rows.as_records())),
		PropChange::Set(Prop::ClickableRanges(ranges.as_records())),
		PropChange::Set(Prop::Pressed(animated.as_records())),
		PropChange::Set(Prop::FrameLengths(frame_lengths.as_records())),
		PropChange::Set(Prop::ValueRange(Some(ValueRange {
			min: 0.,
			max: 10.,
			value: 5.,
		}))),
		PropChange::Set(Prop::ImageSourceRect(Some(SourceRect {
			x: 0,
			y: 0,
			width: 100,
			height: 100,
		}))),
		PropChange::Reset(PropId::Opacity),
	]);
}

fn write_bindings(writer: &mut BatchWriter, dl: &DisplayListBuf) {
	let mut snap_points = SnapPointsBuf::default();
	snap_points.push(&0.);
	snap_points.push(&1.);
	let mut value_ids = ValueIdsBuf::default();
	value_ids.push(&ValueId(1));
	let mut opacity_stops = StopsBuf::new(0., Prop::Opacity(0.));
	opacity_stops.push(1., Prop::Opacity(1.));
	let mut width_stops = StopsBuf::new(0., Prop::Width(Length::Dp(10.)));
	width_stops.push(1., Prop::Width(Length::Dp(100.)));
	let drawings = DrawingsBuf::new(0., Interval {
		easing: Easing {
			x1: 0.,
			y1: 0.,
			x2: 1.,
			y2: 1.,
		},
		from: dl.as_list(),
		to: dl.as_list(),
		end: 1.,
	});
	let grid = sample_drawing_grid(dl);
	writer.set_props(NodeId(0), [
		PropChange::Set(Prop::Drag(Some(Drag {
			kind: DragKind::Movement,
			axis: Axis::Vertical,
			value: ValueId(1),
			min: 0.,
			max: 1.,
			travel_unit: TravelUnit::Dp,
			travel: 100.,
			snap_points: snap_points.as_records(),
			settle: sample_timing(),
			scrolls_content_at: ContentScroll::Never,
			presses: value_ids.as_records(),
			velocity_threshold: Some(500.),
			positional_threshold: Some(0.5),
			coast: None,
			after_long_press: true,
		}))),
		PropChange::Set(Prop::Pinch(Some(Pinch {
			scale: Some(ValueId(1)),
			min_scale: 0.5,
			max_scale: 2.,
			rotation: None,
			pan_x: None,
			pan_y: Some(ValueId(1)),
			min_pan_x: f32::NEG_INFINITY,
			max_pan_x: f32::INFINITY,
			min_pan_y: -40.,
			max_pan_y: 40.,
			coast: Some(1.5),
		}))),
		PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: Mapping::Stops(opacity_stops.as_stops()),
		}),
		PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: Mapping::Stops(width_stops.as_stops()),
		}),
		PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: Mapping::HiddenAt(0.5),
		}),
		PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: Mapping::Drawings(drawings.as_drawings()),
		}),
		PropChange::Bind(Binding {
			value: ValueId(1),
			mapping: Mapping::DrawingGrid(grid.as_grid()),
		}),
	]);
}

#[test]
fn streaming_skips_every_default_prop_and_matches_batch_parse() {
	let mut writer = BatchWriter::new(Vec::new(), header());
	writer.create(NodeId(0), NodeKind::Container);
	writer.set_props(
		NodeId(0),
		PropId::ALL
			.iter()
			.map(|&id| PropChange::Set(id.default_value())),
	);
	writer.set_props(
		NodeId(0),
		PropId::ALL.iter().map(|&id| PropChange::Reset(id)),
	);
	writer.set_root(NodeId(0));
	let bytes = writer.finish();

	let parsed = Batch::parse(&bytes).unwrap();
	assert_eq!(parsed.ops().count(), 4);

	let mut stream = BatchReader::new(&bytes).unwrap();
	assert_eq!(stream.header(), header());
	assert!(matches!(
		stream.next_op().unwrap(),
		Some(StreamOp::Create {
			node: NodeId(0),
			kind: NodeKind::Container
		})
	));

	let Some(StreamOp::SetProps { node, mut props }) = stream.next_op().unwrap() else {
		panic!("expected first SetProps");
	};
	assert_eq!(node, NodeId(0));
	let mut seen_sets = Vec::new();
	while let Some(entry) = props.next_header().unwrap() {
		let PropHeader::Set(id) = entry else {
			panic!("expected Set entry");
		};
		seen_sets.push(id);
	}
	assert_eq!(seen_sets, PropId::ALL);

	let Some(StreamOp::SetProps { mut props, .. }) = stream.next_op().unwrap() else {
		panic!("expected second SetProps");
	};
	let mut seen_resets = Vec::new();
	while let Some(entry) = props.next_header().unwrap() {
		let PropHeader::Reset(id) = entry else {
			panic!("expected Reset entry");
		};
		seen_resets.push(id);
	}
	assert_eq!(seen_resets, PropId::ALL);

	assert!(matches!(
		stream.next_op().unwrap(),
		Some(StreamOp::SetRoot { node: NodeId(0) })
	));
	assert!(stream.next_op().unwrap().is_none());
}

#[test]
fn streaming_skips_complex_variable_length_props_bindings_and_all_ops() {
	let dl = sample_display_list();
	let mut animated = AnimatedValuesBuf::default();
	animated.push(&AnimatedProp::new(Prop::Opacity(0.5)).unwrap());
	animated.push(&AnimatedProp::new(Prop::Width(Length::Dp(40.))).unwrap());

	let mut writer = BatchWriter::new(Vec::new(), header());
	write_value_ops(&mut writer);
	writer.create(NodeId(0), NodeKind::Container);
	writer.create(NodeId(1), NodeKind::TextInput);
	writer.create(NodeId(2), NodeKind::List);
	writer.create(NodeId(3), NodeKind::ScrollY);
	write_complex_props(&mut writer, &dl, &animated);
	write_bindings(&mut writer, &dl);
	writer.enter(NodeId(0), animated.as_records());
	writer.set_children(NodeId(0), &[NodeId(1), NodeId(2), NodeId(3)]);
	writer.set_root(NodeId(0));
	writer.focus(NodeId(1));
	writer.blur(NodeId(1));
	writer.finish_activity(NodeId(0));
	writer.attach_again(NodeId(0));
	writer.request_frame(NodeId(0));
	writer.request_drawn(NodeId(0));
	writer.announce(NodeId(0), "Saved");
	writer.set_system_bar_icons(
		NodeId(0),
		Some(SystemBarIcons::Dark),
		Some(SystemBarIcons::Light),
	);
	writer.scroll_to(NodeId(3), 0., 50.);
	writer.animate_scroll_to(NodeId(3), 0., 100., sample_timing());
	writer.scroll_to_node(NodeId(3), NodeId(1), RevealAt::Nearest, RevealAt::Start);
	writer.set_text(NodeId(1), 1, true, "typed café", TextRange {
		start: 0,
		end: 5,
	});
	writer.list_splice(NodeId(2), 1, 0, 0, 10);
	writer.list_rows(NodeId(2), 0, &[]);
	writer.list_scroll_to(NodeId(2), 2, 3, 12.);
	writer.list_animate_scroll_to(NodeId(2), 3, 4, 16.);
	writer.list_scroll_to_start(NodeId(2), 4);
	writer.list_pause_following(NodeId(2), 4);
	writer.list_scroll_by(NodeId(2), 8.);
	writer.list_wanted(NodeId(2), 0, 5);
	writer.list_reveal(NodeId(2), 5, 2, RevealAt::Center);
	writer.list_animate_reveal(NodeId(2), 6, 3, RevealAt::Nearest);
	writer.list_move(NodeId(2), 7, 1, 4);
	writer.list_refreshed(NodeId(2));
	writer.delete(NodeId(3));

	let bytes = writer.finish();
	let parsed_count = Batch::parse(&bytes).unwrap().ops().count();

	let mut stream = BatchReader::new(&bytes).unwrap();
	let mut streamed_count = 0;
	let mut decoded_width = None;
	let mut bind_count = 0;
	while let Some(op) = stream.next_op().unwrap() {
		streamed_count += 1;
		if let StreamOp::SetProps { mut props, .. } = op {
			while let Some(entry) = props.next_header().unwrap() {
				match entry {
					PropHeader::Set(PropId::Width) => {
						decoded_width = Some(props.read_value().unwrap());
					}
					PropHeader::Bind { .. } => bind_count += 1,
					PropHeader::Set(_) | PropHeader::Reset(_) => {}
				}
			}
		}
	}
	assert_eq!(streamed_count, parsed_count);
	assert_eq!(decoded_width, Some(Prop::Width(Length::Dp(320.))));
	assert_eq!(bind_count, 5);

	let mut stream = BatchReader::new(&bytes).unwrap();
	let mut count_with_early_break = 0;
	let mut first_props = Vec::new();
	while let Some(op) = stream.next_op().unwrap() {
		count_with_early_break += 1;
		if let StreamOp::SetProps { mut props, .. } = op {
			first_props.push(props.next_header().unwrap());
		}
	}
	assert_eq!(count_with_early_break, parsed_count);
	assert_eq!(first_props, [
		Some(PropHeader::Set(PropId::Display)),
		Some(PropHeader::Set(PropId::Drag)),
	]);
}
