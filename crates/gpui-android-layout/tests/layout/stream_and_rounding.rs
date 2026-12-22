use gpui_android_layout::{ApplyError, ApplyStreamError, LayoutTree, Size};
use gpui_android_wire::{
	AttachmentId, Axis, Batch, BatchReader, BatchSeq, BatchWriter, Binding, BoxShadow,
	BoxShadowsBuf, Brush, DefiniteLength, Display, DisplayListBuf, FillRule, FlexDirection,
	FrameId, FrameLength, FrameLengthsBuf, FrameQuantity, Header, Length, Mapping, NodeId,
	NodeKind, Position, Prop, PropChange, PropId, Rgba, Segment, Sides, StopsBuf, TextRun,
	TextRunsBuf, ValueId, ValueSource,
};

use crate::support::{DECORATION, SCREEN, children, content_sizes, frames, no_text, set, text};

fn encode(write: impl FnOnce(&mut BatchWriter)) -> Vec<u8> {
	let mut writer = BatchWriter::new(Vec::new(), Header {
		attachment: AttachmentId(1),
		seq: BatchSeq(1),
	});
	write(&mut writer);
	writer.finish()
}

fn apply_stream(tree: &mut LayoutTree, bytes: &[u8]) {
	let reader = BatchReader::new(bytes).expect("the writer writes well-formed batches");
	tree.apply_stream(reader)
		.expect("the batch leaves a well-formed tree");
}

fn apply_batch(tree: &mut LayoutTree, bytes: &[u8]) {
	let batch = Batch::parse(bytes).expect("the writer writes well-formed batches");
	tree.apply(&batch)
		.expect("the batch leaves a well-formed tree");
}

fn sample_display_list() -> DisplayListBuf {
	let mut dl = DisplayListBuf::new(120., 40.);
	dl.fill(FillRule::NonZero, Brush::Solid(Rgba(0x1122_33ff)), &[
		Segment::MoveTo { x: 0., y: 0. },
		Segment::LineTo { x: 120., y: 0. },
		Segment::LineTo { x: 120., y: 40. },
		Segment::Close,
	]);
	dl
}

fn complex_initial_batch() -> Vec<u8> {
	let dl = sample_display_list();
	let mut runs = TextRunsBuf::default();
	let mut run = TextRun::new(0, 6);
	run.text_color = Some(Rgba(0x4455_66ff));
	runs.push(&run);
	let mut shadows = BoxShadowsBuf::default();
	shadows.push(&BoxShadow {
		color: Rgba(0x0000_0040),
		offset_x: 0.,
		offset_y: 2.,
		blur: 4.,
		spread: 0.,
	});
	let mut opacity_stops = StopsBuf::new(0., Prop::Opacity(0.));
	opacity_stops.push(1., Prop::Opacity(1.));
	let mut frame_lengths = FrameLengthsBuf::default();
	frame_lengths.push(&FrameLength {
		prop: PropId::Width,
		frame: FrameId(7),
		quantity: FrameQuantity::Width,
		scale: 1.,
		offset: 4.,
	});
	frame_lengths.push(&FrameLength {
		prop: PropId::TranslateX,
		frame: FrameId(7),
		quantity: FrameQuantity::Left,
		scale: 1.,
		offset: 0.,
	});

	encode(|w| {
		w.create_value(ValueId(1), 0., ValueSource::Free);
		w.create(NodeId(0), NodeKind::Container);
		set(w, 0, [
			Prop::Display(Display::Grid),
			Prop::GridColumns(Some(2)),
			Prop::ColumnGap(DefiniteLength::Dp(8.)),
			Prop::PaddingTop(DefiniteLength::Dp(6.)),
			Prop::SafeAreaPadding(Sides::TOP),
			Prop::BorderTopWidth(2.),
			Prop::BorderOverlay(true),
			Prop::Background(Rgba(0xffee_ddff)),
			Prop::BoxShadows(shadows.as_records()),
			Prop::TestTag("grid-root"),
		]);
		w.create(NodeId(1), NodeKind::Text);
		set(w, 1, [
			Prop::Text("Hello world"),
			Prop::TextRuns(runs.as_runs()),
			Prop::TrackedFrame(Some(FrameId(7))),
			Prop::TextColor(Rgba(0x1111_11ff)),
		]);
		w.create(NodeId(2), NodeKind::Canvas);
		w.set_props(NodeId(2), [
			PropChange::Set(Prop::Position(Position::Absolute)),
			PropChange::Set(Prop::Height(Length::Dp(30.))),
			PropChange::Set(Prop::DisplayList(dl.as_list())),
			PropChange::Set(Prop::FrameLengths(frame_lengths.as_records())),
			PropChange::Set(Prop::TranslateX(DefiniteLength::Dp(5.))),
			PropChange::Bind(Binding {
				value: ValueId(1),
				mapping: Mapping::Stops(opacity_stops.as_stops()),
			}),
		]);
		w.create(NodeId(3), NodeKind::ScrollY);
		set(w, 3, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Height(Length::Dp(80.)),
		]);
		w.create(NodeId(4), NodeKind::List);
		set(w, 4, [Prop::ListAxis(Axis::Vertical)]);
		w.create(NodeId(5), NodeKind::Container);
		set(w, 5, [Prop::Height(Length::Dp(25.))]);
		w.list_splice(NodeId(4), 1, 0, 0, 1);
		w.list_rows(NodeId(4), 0, &[NodeId(5)]);
		w.create(NodeId(6), NodeKind::Overlay);
		children(w, 3, [4]);
		children(w, 0, [1, 2, 3, 6]);
		w.set_root(NodeId(0));
	})
}

#[test]
fn apply_stream_matches_apply_on_complex_tree_and_updates() {
	let batch1 = complex_initial_batch();
	let batch2 = encode(|w| {
		w.set_props(NodeId(2), [
			PropChange::Set(Prop::Opacity(0.5)),
			PropChange::Reset(PropId::FrameLengths),
		]);
		w.delete_value(ValueId(1));
		set(w, 1, [Prop::Text("Updated text content")]);
	});

	let mut batch_tree = LayoutTree::new(2.);
	let mut stream_tree = LayoutTree::new(2.);

	for bytes in [&batch1, &batch2] {
		apply_batch(&mut batch_tree, bytes);
		apply_stream(&mut stream_tree, bytes);

		let mut unfollow_a = Vec::new();
		let mut unfollow_b = Vec::new();
		batch_tree.unfollow_frame_lengths(|n, p| unfollow_a.push((n, p)));
		stream_tree.unfollow_frame_lengths(|n, p| unfollow_b.push((n, p)));
		assert_eq!(unfollow_a, unfollow_b);

		batch_tree.compute(SCREEN, text(12.));
		stream_tree.compute(SCREEN, text(12.));

		assert_eq!(frames(&batch_tree), frames(&stream_tree));
		assert_eq!(content_sizes(&batch_tree), content_sizes(&stream_tree));

		let mut resolved_a = Vec::new();
		let mut resolved_b = Vec::new();
		batch_tree.resolve_frame_lengths(|n, p| resolved_a.push((n, p)));
		stream_tree.resolve_frame_lengths(|n, p| resolved_b.push((n, p)));
		assert_eq!(resolved_a, resolved_b);

		let row_a = batch_tree.compute_row(NodeId(5), 200., no_text);
		let row_b = stream_tree.compute_row(NodeId(5), 200., no_text);
		assert_eq!(row_a, row_b);
		assert_eq!(frames(&batch_tree), frames(&stream_tree));
	}
}

#[test]
fn apply_stream_reports_apply_and_decode_errors() {
	let sparse = encode(|w| {
		w.create(NodeId(2), NodeKind::Container);
	});
	let mut tree = LayoutTree::new(1.);
	let reader = BatchReader::new(&sparse).unwrap();
	assert_eq!(
		tree.apply_stream(reader),
		Err(ApplyStreamError::Apply(ApplyError::SparseId {
			node: NodeId(2),
		}))
	);

	let detached = encode(|w| {
		w.create(NodeId(0), NodeKind::Container);
	});
	let mut tree = LayoutTree::new(1.);
	let reader = BatchReader::new(&detached).unwrap();
	assert_eq!(
		tree.apply_stream(reader),
		Err(ApplyStreamError::Apply(ApplyError::Detached {
			node: NodeId(0),
		}))
	);

	let mut truncated = encode(|w| {
		w.create(NodeId(0), NodeKind::Container);
		set(w, 0, [Prop::TestTag("hello world")]);
		w.set_root(NodeId(0));
	});
	truncated.truncate(truncated.len() - 3);
	let mut tree = LayoutTree::new(1.);
	let reader = BatchReader::new(&truncated).unwrap();
	assert!(matches!(
		tree.apply_stream(reader),
		Err(ApplyStreamError::Decode(_))
	));
}

fn visual_update_initial_batch(dl: &DisplayListBuf) -> Vec<u8> {
	let mut opacity_stops = StopsBuf::new(0., Prop::Opacity(0.2));
	opacity_stops.push(1., Prop::Opacity(1.));

	encode(|w| {
		w.create_value(ValueId(1), 0., ValueSource::Free);
		w.create(NodeId(0), NodeKind::Container);
		set(w, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Width(Length::Dp(200.)),
		]);
		w.create(NodeId(1), NodeKind::Text);
		w.set_props(NodeId(1), [
			PropChange::Set(Prop::Text("Stable label")),
			PropChange::Bind(Binding {
				value: ValueId(1),
				mapping: Mapping::Stops(opacity_stops.as_stops()),
			}),
		]);
		w.create(NodeId(2), NodeKind::Canvas);
		set(w, 2, [
			Prop::Height(Length::Dp(40.)),
			Prop::DisplayList(dl.as_list()),
		]);
		children(w, 0, [1, 2]);
		w.set_root(NodeId(0));
	})
}

#[test]
fn visual_only_set_props_skips_dirtying_and_clears_driven_values() {
	let dl = sample_display_list();
	let mut shadows = BoxShadowsBuf::default();
	shadows.push(&BoxShadow {
		color: Rgba(0x0000_0055),
		offset_x: 1.,
		offset_y: 2.,
		blur: 3.,
		spread: 0.,
	});

	let mut tree = LayoutTree::new(1.);
	apply_stream(&mut tree, &visual_update_initial_batch(&dl));

	let mut measures = 0_usize;
	tree.compute(SCREEN, |node, constraints| {
		measures += 1;
		text(12.)(node, constraints)
	});
	assert!(measures > 0);
	let initial_frames = frames(&tree);

	let visual_update = encode(|w| {
		set(w, 0, [
			Prop::Background(Rgba(0x1122_33ff)),
			Prop::BoxShadows(shadows.as_records()),
			Prop::TestTag("updated-root"),
		]);
		set(w, 1, [
			Prop::TextColor(Rgba(0xaa00_00ff)),
			Prop::Opacity(0.75),
			Prop::Underline(Some(DECORATION)),
		]);
		set(w, 2, [Prop::DisplayList(dl.as_list()), Prop::Opacity(0.5)]);
		w.delete_value(ValueId(1));
	});
	apply_stream(&mut tree, &visual_update);

	measures = 0;
	tree.compute(SCREEN, |node, constraints| {
		measures += 1;
		text(12.)(node, constraints)
	});
	assert_eq!(
		measures, 0,
		"visual-only SetProps must not dirty layout or remeasure text"
	);
	assert_eq!(frames(&tree), initial_frames);

	let noop_layout = encode(|w| {
		set(w, 0, [Prop::Width(Length::Dp(200.))]);
	});
	apply_stream(&mut tree, &noop_layout);

	measures = 0;
	tree.compute(SCREEN, |node, constraints| {
		measures += 1;
		text(12.)(node, constraints)
	});
	assert_eq!(
		measures, 0,
		"setting a layout prop to its current value must not dirty layout"
	);
	assert_eq!(frames(&tree), initial_frames);
}

fn write_fractional_base_nodes(w: &mut BatchWriter, sibling1_height: f32) {
	w.create(NodeId(0), NodeKind::Container);
	set(w, 0, [
		Prop::Display(Display::Flex),
		Prop::FlexDirection(FlexDirection::Column),
		Prop::Width(Length::Fraction(1.)),
	]);
	w.create(NodeId(1), NodeKind::Container);
	set(w, 1, [Prop::Height(Length::Dp(sibling1_height))]);
	w.create(NodeId(2), NodeKind::Container);
	set(w, 2, [
		Prop::Display(Display::Flex),
		Prop::FlexDirection(FlexDirection::Row),
		Prop::PaddingLeft(DefiniteLength::Dp(3.2)),
		Prop::PaddingTop(DefiniteLength::Dp(2.4)),
	]);
	w.create(NodeId(3), NodeKind::Container);
	set(w, 3, [
		Prop::Width(Length::Dp(41.7)),
		Prop::Height(Length::Dp(19.6)),
	]);
	w.create(NodeId(4), NodeKind::Container);
	w.create(NodeId(5), NodeKind::Container);
	set(w, 5, [
		Prop::Display(Display::Flex),
		Prop::FlexDirection(FlexDirection::Column),
		Prop::PaddingLeft(DefiniteLength::Dp(11.1)),
		Prop::PaddingTop(DefiniteLength::Dp(6.7)),
	]);
}

#[test]
fn dirty_rounding_matches_fresh_layout_across_fractional_shifts_reparent_hidden_and_oof() {
	let density = 1.333_333_4;
	let viewport = Size {
		width: Some(375.5),
		height: Some(711.25),
	};

	let mut incremental = LayoutTree::new(density);
	let step1 = encode(|w| {
		write_fractional_base_nodes(w, 10.3);
		set(w, 4, [
			Prop::Position(Position::Absolute),
			Prop::InsetLeft(Length::Dp(7.4)),
			Prop::InsetTop(Length::Dp(5.3)),
			Prop::Width(Length::Dp(22.5)),
			Prop::Height(Length::Dp(11.8)),
		]);
		children(w, 2, [3, 4]);
		children(w, 0, [1, 2, 5]);
		w.set_root(NodeId(0));
	});
	apply_stream(&mut incremental, &step1);
	incremental.compute(viewport, no_text);

	apply_stream(
		&mut incremental,
		&encode(|w| set(w, 1, [Prop::Height(Length::Dp(14.8))])),
	);
	incremental.compute(viewport, no_text);

	apply_stream(
		&mut incremental,
		&encode(|w| set(w, 2, [Prop::Display(Display::None)])),
	);
	incremental.compute(viewport, no_text);
	assert_eq!(frames(&incremental)[2], [0., 0., 0., 0.]);
	assert_eq!(frames(&incremental)[3], [0., 0., 0., 0.]);
	assert_eq!(frames(&incremental)[4], [0., 0., 0., 0.]);

	apply_stream(
		&mut incremental,
		&encode(|w| set(w, 2, [Prop::Display(Display::Flex)])),
	);
	incremental.compute(viewport, no_text);

	apply_stream(
		&mut incremental,
		&encode(|w| {
			children(w, 2, []);
			children(w, 5, [3]);
			w.delete(NodeId(4));
		}),
	);
	incremental.compute(viewport, no_text);

	let final_fresh = encode(|w| {
		write_fractional_base_nodes(w, 14.8);
		children(w, 5, [3]);
		children(w, 0, [1, 2, 5]);
		w.delete(NodeId(4));
		w.set_root(NodeId(0));
	});
	let mut fresh = LayoutTree::new(density);
	apply_stream(&mut fresh, &final_fresh);
	fresh.compute(viewport, no_text);

	assert_eq!(frames(&incremental), frames(&fresh));
}

#[test]
fn removing_last_tracker_and_outer_follower_in_one_batch_clears_outer_follows() {
	let mut frame_lengths = FrameLengthsBuf::default();
	frame_lengths.push(&FrameLength {
		prop: PropId::Height,
		frame: FrameId(1),
		quantity: FrameQuantity::Height,
		scale: 1.,
		offset: 0.,
	});

	let mut tree = LayoutTree::new(1.);
	let setup = encode(|w| {
		w.create(NodeId(0), NodeKind::Container);
		set(w, 0, [
			Prop::Display(Display::Flex),
			Prop::FlexDirection(FlexDirection::Column),
			Prop::Width(Length::Dp(300.)),
			Prop::Height(Length::Dp(600.)),
		]);
		// Header tracked under root.
		w.create(NodeId(1), NodeKind::Container);
		set(w, 1, [
			Prop::Height(Length::Dp(50.)),
			Prop::TrackedFrame(Some(FrameId(1))),
		]);
		// List with a row whose prop follows the header outside the row (`outer_follows`).
		w.create(NodeId(2), NodeKind::List);
		set(w, 2, [Prop::Height(Length::Dp(400.))]);
		w.create(NodeId(3), NodeKind::Container);
		set(w, 3, [Prop::FrameLengths(frame_lengths.as_records())]);
		w.list_splice(NodeId(2), 1, 0, 0, 1);
		w.list_rows(NodeId(2), 0, &[NodeId(3)]);
		children(w, 0, [1, 2]);
		w.set_root(NodeId(0));
	});
	apply_stream(&mut tree, &setup);
	tree.compute(SCREEN, no_text);
	let mut resolved = Vec::new();
	tree.resolve_frame_lengths(|n, p| resolved.push((n, p)));
	assert_eq!(resolved, [(NodeId(3), Prop::Height(Length::Dp(50.)))]);

	// Remove both the last tracker and the last follower in one batch (e.g. navigating away).
	let teardown = encode(|w| {
		w.list_splice(NodeId(2), 2, 0, 1, 0);
		children(w, 0, []);
		w.delete(NodeId(1));
		w.delete(NodeId(2));
		w.delete(NodeId(3));
	});
	apply_stream(&mut tree, &teardown);
	tree.compute(SCREEN, no_text);

	resolved.clear();
	tree.resolve_frame_lengths(|n, p| resolved.push((n, p)));
	assert_eq!(resolved, []);
}
