//! A prop that follows another node's laid-out frame takes its length once both are laid out, and
//! a layout prop does so only where its length cannot move that frame.

use gpui_android_layout::{ApplyError, Constraint, LayoutTree, Size};
use gpui_android_wire::{
	Axis, BatchWriter, DefiniteLength, Display, FrameId, FrameLength, FrameLengthsBuf,
	FrameQuantity, Length, NodeId, NodeKind, Position, Prop, PropId, ValueId, ValueIdsBuf,
	ValueSource,
};

use crate::lists::list;
use crate::support::{SCREEN, apply, children, frames, no_text, set, text, try_apply};

const TAB: FrameId = FrameId(7);

/// A flex row, at 2 pixels to the dp, of the containers 1 and 2, 60 and 100 dp wide and 20 dp
/// tall, with 2 tracking [`TAB`], and then the container 3, 3 dp tall, which is absolutely
/// positioned if it is `out_of_flow`.
fn tabs(out_of_flow: bool) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		for node in 0..4 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 0, [Prop::Display(Display::Flex)]);
		for (node, width) in [(1, 60.), (2, 100.)] {
			set(writer, node, [
				Prop::Width(Length::Dp(width)),
				Prop::Height(Length::Dp(20.)),
			]);
		}
		set(writer, 2, [Prop::TrackedFrame(Some(TAB))]);
		set(writer, 3, [Prop::Height(Length::Dp(3.))]);
		if out_of_flow {
			set(writer, 3, [Prop::Position(Position::Absolute)]);
		}
		children(writer, 0, [1, 2, 3]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// `quantity` of the frame of [`TAB`], for `prop`.
fn of_tab(prop: PropId, quantity: FrameQuantity) -> FrameLength {
	FrameLength {
		prop,
		frame: TAB,
		quantity,
		scale: 1.,
		offset: 0.,
	}
}

fn follow<const N: usize>(writer: &mut BatchWriter, node: u32, lengths: [FrameLength; N]) {
	let mut buf = FrameLengthsBuf::default();
	for length in &lengths {
		buf.push(length);
	}
	set(writer, node, [Prop::FrameLengths(buf.as_records())]);
}

/// Lays `tree` out and resolves its frame lengths.
fn resolved(tree: &mut LayoutTree) -> Vec<(u32, Prop<'static>)> {
	resolved_measuring(tree, no_text)
}

/// Lays `tree` out, its text measured by `measure`, and resolves its frame lengths.
fn resolved_measuring(
	tree: &mut LayoutTree, measure: impl FnMut(NodeId, Size<Constraint>) -> Size<f32>,
) -> Vec<(u32, Prop<'static>)> {
	tree.compute(SCREEN, measure);
	let mut shown = Vec::new();
	tree.resolve_frame_lengths(|node, prop| shown.push((node.0, prop)));
	shown
}

/// The props that the batches applied to `tree` stopped from following a frame.
fn unfollowed(tree: &mut LayoutTree) -> Vec<(u32, Prop<'static>)> {
	let mut shown = Vec::new();
	tree.unfollow_frame_lengths(|node, prop| shown.push((node.0, prop)));
	shown
}

/// Lays `tree` out and resolves its frame lengths twice, showing them after each, as a host does,
/// and returns what each resolution showed.
fn twice(tree: &mut LayoutTree) -> [Vec<(u32, Prop<'static>)>; 2] {
	[(), ()].map(|()| {
		let shown = resolved(tree);
		for &(node, prop) in &shown {
			tree.show(NodeId(node), prop);
		}
		shown
	})
}

#[test]
fn a_prop_takes_its_length_in_dp_from_the_frame_that_its_id_names() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		set(writer, 3, [Prop::InsetLeft(Length::Dp(30.))]);
		let gap = FrameLength {
			scale: 0.75,
			offset: 8.,
			..of_tab(PropId::BorderGapLength, FrameQuantity::Width)
		};
		follow(writer, 3, [
			of_tab(PropId::Width, FrameQuantity::Width),
			of_tab(PropId::TranslateX, FrameQuantity::Left),
			gap,
		]);
	});
	assert_eq!(resolved(&mut tree), [
		(3, Prop::Width(Length::Dp(100.))),
		// From where the container is laid out, 30 dp in.
		(3, Prop::TranslateX(DefiniteLength::Dp(30.))),
		(3, Prop::BorderGapLength(83.)),
	]);
	assert_eq!(resolved(&mut tree), [], "nothing changed");
}

#[test]
fn a_width_shown_at_once_is_laid_out_again_and_moves_no_frame_that_is_followed() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	let shown = resolved(&mut tree);
	let first = frames(&tree);
	for (node, prop) in shown {
		tree.show(NodeId(node), prop);
	}
	let again = resolved(&mut tree);
	let second = frames(&tree);
	assert_eq!(second[..3], first[..3]);
	assert_eq!(second[3], [0., 0., 200., 6.]);
	assert_eq!(again, [], "the second layout resolves the same length");
}

#[test]
fn a_width_in_flow_shows_its_own_and_a_drawn_length_follows_anyway() {
	let mut tree = tabs(false);
	apply(&mut tree, |writer| {
		follow(writer, 3, [
			of_tab(PropId::Width, FrameQuantity::Width),
			of_tab(PropId::TranslateX, FrameQuantity::Left),
		]);
	});
	// The container is laid out after both tabs, 160 dp in.
	assert_eq!(resolved(&mut tree), [(
		3,
		Prop::TranslateX(DefiniteLength::Dp(-100.))
	)]);
}

const HEADER: FrameId = FrameId(9);

/// At 2 pixels to the dp, the header 1, out of flow and as wide as the screen, which tracks
/// [`HEADER`] and holds the text 2, and the content 3, out of flow if `out_of_flow`, which holds
/// the container 4, as tall as the header, and then 5, drawn that far down.
fn under_a_header(out_of_flow: bool) -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		writer.create(NodeId(2), NodeKind::Text);
		for node in 3..6 {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 1, [
			Prop::Position(Position::Absolute),
			Prop::InsetLeft(Length::Dp(0.)),
			Prop::InsetRight(Length::Dp(0.)),
			Prop::TrackedFrame(Some(HEADER)),
		]);
		set(writer, 2, [Prop::Text("Title")]);
		children(writer, 1, [2]);
		if out_of_flow {
			set(writer, 3, [Prop::Position(Position::Absolute)]);
		}
		let height = FrameLength {
			prop: PropId::Height,
			frame: HEADER,
			quantity: FrameQuantity::Height,
			scale: 1.,
			offset: 0.,
		};
		follow(writer, 4, [height]);
		follow(writer, 5, [FrameLength {
			prop: PropId::TranslateY,
			..height
		}]);
		children(writer, 3, [4, 5]);
		children(writer, 0, [1, 3]);
		writer.set_root(NodeId(0));
	});
	tree
}

#[test]
fn a_height_follows_a_frame_as_its_text_grows_and_moves_no_frame_that_is_followed() {
	let mut tree = under_a_header(true);
	// The title takes one line, 20 pixels tall.
	let shown = resolved_measuring(&mut tree, text(10.));
	assert_eq!(shown, [
		(4, Prop::Height(Length::Dp(10.))),
		(5, Prop::TranslateY(DefiniteLength::Dp(10.))),
	]);
	for &(node, prop) in &shown {
		tree.show(NodeId(node), prop);
	}
	assert_eq!(
		resolved_measuring(&mut tree, text(10.)),
		[],
		"the second layout resolves the same lengths"
	);
	assert_eq!(frames(&tree)[4][3], 20.);
	// A larger font scale breaks the title into two lines.
	tree.measure_again(NodeId(2));
	assert_eq!(resolved_measuring(&mut tree, text(60.)), [
		(4, Prop::Height(Length::Dp(20.))),
		(5, Prop::TranslateY(DefiniteLength::Dp(20.))),
	]);
}

#[test]
fn a_height_in_flow_shows_its_own_and_a_drawn_length_follows_anyway() {
	let mut tree = under_a_header(false);
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [(
		5,
		Prop::TranslateY(DefiniteLength::Dp(10.))
	)]);
}

/// `prop` at the height of the frame that [`HEADER`] names.
fn header_height(prop: PropId) -> FrameLength {
	FrameLength {
		prop,
		frame: HEADER,
		quantity: FrameQuantity::Height,
		scale: 1.,
		offset: 0.,
	}
}

#[test]
fn a_padding_out_of_flow_follows_a_frame_and_moves_what_it_holds_down_as_the_text_grows() {
	let mut tree = under_a_header(true);
	apply(&mut tree, |writer| {
		follow(writer, 3, [header_height(PropId::PaddingTop)]);
	});
	let shown = resolved_measuring(&mut tree, text(10.));
	assert_eq!(shown, [
		(3, Prop::PaddingTop(DefiniteLength::Dp(10.))),
		(4, Prop::Height(Length::Dp(10.))),
		(5, Prop::TranslateY(DefiniteLength::Dp(10.))),
	]);
	for &(node, prop) in &shown {
		tree.show(NodeId(node), prop);
	}
	assert_eq!(resolved_measuring(&mut tree, text(10.)), []);
	assert_eq!(frames(&tree)[4][1], 20., "below the header's 20 pixels");
	tree.measure_again(NodeId(2));
	assert_eq!(
		resolved_measuring(&mut tree, text(60.))[0],
		(3, Prop::PaddingTop(DefiniteLength::Dp(20.)))
	);
}

#[test]
fn a_padding_in_flow_shows_its_own() {
	let mut tree = under_a_header(false);
	apply(&mut tree, |writer| {
		follow(writer, 3, [header_height(PropId::PaddingTop)]);
	});
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [(
		5,
		Prop::TranslateY(DefiniteLength::Dp(10.))
	)]);
}

/// Lays `tree` out and resolves the ranges of its driven values.
fn ranged(
	tree: &mut LayoutTree, measure: impl FnMut(NodeId, Size<Constraint>) -> Size<f32>,
) -> Vec<(u32, u32, f32)> {
	tree.compute(SCREEN, measure);
	let mut ranged = Vec::new();
	tree.resolve_value_ranges(|value, reader, length| ranged.push((value.0, reader.0, length)));
	ranged
}

#[test]
fn a_movement_s_range_follows_the_frame_named_for_the_node_whose_scrolls_move_it() {
	let mut tree = under_a_header(false);
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(6), 0., ValueSource::ScrollMovementToFrame {
			axis: Axis::Vertical,
			frame: HEADER,
			quantity: FrameQuantity::Height,
			scale: -1.,
			offset: 4.,
		});
	});
	assert_eq!(
		ranged(&mut tree, text(10.)),
		[],
		"no node's scrolls move it"
	);
	apply(&mut tree, |writer| {
		let mut linked = ValueIdsBuf::default();
		linked.push(&ValueId(6));
		set(writer, 3, [Prop::ScrollValues(linked.as_records())]);
	});
	assert_eq!(ranged(&mut tree, text(10.)), [(6, 3, -6.)]);
	assert_eq!(ranged(&mut tree, text(10.)), [], "nothing changed");
	tree.measure_again(NodeId(2));
	assert_eq!(ranged(&mut tree, text(60.)), [(6, 3, -16.)]);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::TrackedFrame(None)]);
	});
	tree.measure_again(NodeId(2));
	assert_eq!(
		ranged(&mut tree, text(10.)),
		[],
		"a range that follows no frame keeps its length"
	);
}

#[test]
fn a_translation_s_fractions_are_of_a_frame_s_length_until_it_stops_following() {
	let mut tree = under_a_header(true);
	apply(&mut tree, |writer| {
		follow(writer, 5, [header_height(PropId::TranslateYRelativeTo)]);
	});
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [
		(4, Prop::Height(Length::Dp(10.))),
		(5, Prop::TranslateYRelativeTo(Some(10.))),
	]);
	apply(&mut tree, |writer| follow(writer, 5, []));
	assert_eq!(unfollowed(&mut tree), [(
		5,
		Prop::TranslateYRelativeTo(None)
	)]);
}

/// At 2 pixels to the dp, the header 1, out of flow and as wide as the screen, which tracks
/// [`HEADER`] and holds the text 2, under it the list 3, which fills the screen and whose
/// indicator that it refreshes comes down from 8 dp below the header, and the containers 4 and 5,
/// which show the list's two rows. 4 is as tall as the header, and 5 is 30 dp tall.
fn list_under_a_header() -> LayoutTree {
	let mut tree = LayoutTree::new(2.);
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		writer.create(NodeId(1), NodeKind::Container);
		writer.create(NodeId(2), NodeKind::Text);
		writer.create(NodeId(3), NodeKind::List);
		set(writer, 1, [
			Prop::Position(Position::Absolute),
			Prop::InsetLeft(Length::Dp(0.)),
			Prop::InsetRight(Length::Dp(0.)),
			Prop::TrackedFrame(Some(HEADER)),
		]);
		set(writer, 2, [Prop::Text("Title")]);
		children(writer, 1, [2]);
		set(writer, 3, [
			Prop::Width(Length::Fraction(1.)),
			Prop::Height(Length::Fraction(1.)),
		]);
		follow(writer, 3, [FrameLength {
			offset: 8.,
			..header_height(PropId::ListRefreshOffset)
		}]);
		writer.list_splice(NodeId(3), 1, 0, 0, 2);
		writer.create(NodeId(4), NodeKind::Container);
		writer.create(NodeId(5), NodeKind::Container);
		follow(writer, 4, [header_height(PropId::Height)]);
		set(writer, 5, [Prop::Height(Length::Dp(30.))]);
		writer.list_rows(NodeId(3), 0, &[NodeId(4), NodeId(5)]);
		children(writer, 0, [3, 1]);
		writer.set_root(NodeId(0));
	});
	tree
}

/// Lays out the row that `row` shows in the width of the screen, and resolves its frame lengths.
fn resolved_row(tree: &mut LayoutTree, row: u32) -> Vec<(u32, Prop<'static>)> {
	tree.compute_row(NodeId(row), 400., no_text);
	let mut shown = Vec::new();
	tree.resolve_frame_lengths(|node, prop| shown.push((node.0, prop)));
	shown
}

#[test]
fn a_row_and_a_list_s_refresh_offset_follow_a_header_over_the_list_as_its_text_grows() {
	let mut tree = list_under_a_header();
	// The title takes one line, 20 pixels tall.
	let shown = resolved_measuring(&mut tree, text(10.));
	assert_eq!(shown, [
		(3, Prop::ListRefreshOffset(18.)),
		(4, Prop::Height(Length::Dp(10.))),
	]);
	for &(node, prop) in &shown {
		tree.show(NodeId(node), prop);
	}
	assert_eq!(
		resolved_row(&mut tree, 4),
		[],
		"the row's layout resolves the same length"
	);
	assert_eq!(frames(&tree)[0], [0., 0., 400., 20.]);
	// A larger font scale breaks the title into two lines, and the row follows without being laid
	// out.
	tree.measure_again(NodeId(2));
	assert_eq!(resolved_measuring(&mut tree, text(60.)), [
		(3, Prop::ListRefreshOffset(28.)),
		(4, Prop::Height(Length::Dp(20.))),
	]);
}

#[test]
fn a_row_in_an_overlay_over_the_tree_follows_a_header_beside_its_list() {
	let mut tree = list_under_a_header();
	apply(&mut tree, |writer| {
		children(writer, 0, []);
		writer.create(NodeId(6), NodeKind::Overlay);
		children(writer, 6, [3, 1]);
		writer.show_overlay(NodeId(6));
	});
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [
		(3, Prop::ListRefreshOffset(18.)),
		(4, Prop::Height(Length::Dp(10.))),
	]);
}

#[test]
fn a_row_follows_a_frame_that_it_names_before_one_outside_it_and_no_left_edge_outside_it() {
	let mut tree = list_under_a_header();
	// 6, in the row 5, tracks the header's id and is 30 dp tall, and 7 is drawn that far down.
	apply(&mut tree, |writer| {
		writer.create(NodeId(6), NodeKind::Container);
		writer.create(NodeId(7), NodeKind::Container);
		set(writer, 6, [
			Prop::Height(Length::Dp(30.)),
			Prop::TrackedFrame(Some(HEADER)),
		]);
		follow(writer, 7, [header_height(PropId::TranslateY)]);
		children(writer, 5, [6, 7]);
		follow(writer, 4, [header_height(PropId::Height), FrameLength {
			quantity: FrameQuantity::Left,
			..header_height(PropId::TranslateX)
		}]);
	});
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [
		(3, Prop::ListRefreshOffset(18.)),
		(4, Prop::Height(Length::Dp(10.))),
	]);
	assert_eq!(resolved_row(&mut tree, 5), [(
		7,
		Prop::TranslateY(DefiniteLength::Dp(30.))
	)]);
}

#[test]
fn a_height_in_a_row_that_holds_a_tracked_frame_shows_its_own_and_a_drawn_length_follows_anyway() {
	let mut tree = list_under_a_header();
	apply(&mut tree, |writer| {
		writer.create(NodeId(6), NodeKind::Container);
		set(writer, 6, [Prop::TrackedFrame(Some(TAB))]);
		children(writer, 4, [6]);
		follow(writer, 4, [
			header_height(PropId::Height),
			header_height(PropId::TranslateY),
		]);
	});
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [
		(3, Prop::ListRefreshOffset(18.)),
		(4, Prop::TranslateY(DefiniteLength::Dp(10.))),
	]);
}

#[test]
fn a_row_that_the_host_let_go_of_follows_no_frame_outside_it() {
	let mut tree = list_under_a_header();
	tree.release_row(NodeId(3), NodeId(4));
	assert_eq!(resolved_measuring(&mut tree, text(10.)), [(
		3,
		Prop::ListRefreshOffset(18.)
	)]);
}

/// The width of the frame that `frame` names.
fn width_of(frame: FrameId) -> FrameLength {
	FrameLength {
		frame,
		..of_tab(PropId::Width, FrameQuantity::Width)
	}
}

#[test]
fn a_width_shows_its_own_where_the_node_out_of_flow_holds_a_node_that_an_id_names() {
	let mut tree = tabs(true);
	// 4 and 5 are in the container 3, which is out of flow, and 5 follows the frame of 4.
	apply(&mut tree, |writer| {
		for node in [4, 5] {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 4, [
			Prop::Width(Length::Dp(10.)),
			Prop::TrackedFrame(Some(FrameId(8))),
		]);
		follow(writer, 5, [width_of(FrameId(8))]);
		children(writer, 3, [4, 5]);
	});
	assert_eq!(resolved(&mut tree), []);
	// Another width that followed the frame of 4 would move it.
	apply(&mut tree, |writer| {
		follow(writer, 5, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	assert_eq!(resolved(&mut tree), []);
}

#[test]
fn widths_that_follow_each_others_frames_show_their_own() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [Prop::Position(Position::Absolute)]);
		children(writer, 0, [1, 2, 3, 4]);
		set(writer, 3, [Prop::TrackedFrame(Some(FrameId(8)))]);
		follow(writer, 3, [width_of(FrameId(9))]);
		set(writer, 4, [Prop::TrackedFrame(Some(FrameId(9)))]);
		follow(writer, 4, [width_of(FrameId(8))]);
	});
	assert_eq!(resolved(&mut tree), []);
}

#[test]
fn a_width_follows_the_frame_of_a_node_around_it() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		set(writer, 0, [Prop::TrackedFrame(Some(FrameId(9)))]);
		follow(writer, 3, [width_of(FrameId(9))]);
	});
	// The root is as wide as the tabs.
	assert_eq!(twice(&mut tree), [
		vec![(3, Prop::Width(Length::Dp(160.)))],
		vec![]
	]);
}

#[test]
fn a_left_edge_that_a_shown_width_moves_is_followed_after_the_next_layout() {
	let mut tree = tabs(true);
	// The container 3 is as far right as it can be, so its width moves its left edge.
	apply(&mut tree, |writer| {
		set(writer, 3, [Prop::InsetRight(Length::Dp(0.))]);
		follow(writer, 3, [
			of_tab(PropId::Width, FrameQuantity::Width),
			of_tab(PropId::TranslateX, FrameQuantity::Left),
		]);
	});
	assert_eq!(twice(&mut tree), [
		vec![
			(3, Prop::Width(Length::Dp(100.))),
			(3, Prop::TranslateX(DefiniteLength::Dp(-100.))),
		],
		vec![(3, Prop::TranslateX(DefiniteLength::Dp(0.)))],
	]);
}

#[test]
fn a_width_that_stops_following_shows_its_own_value_before_the_layout() {
	let mut tree = tabs(true);
	// 5, out of flow in the row 4, follows the tab 2, and 6 follows the frame of 4.
	apply(&mut tree, |writer| {
		for node in [4, 5, 6] {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 4, [
			Prop::Display(Display::Flex),
			Prop::TrackedFrame(Some(FrameId(8))),
		]);
		set(writer, 5, [Prop::Position(Position::Absolute)]);
		follow(writer, 5, [of_tab(PropId::Width, FrameQuantity::Width)]);
		set(writer, 6, [Prop::Position(Position::Absolute)]);
		follow(writer, 6, [width_of(FrameId(8))]);
		children(writer, 4, [5]);
		children(writer, 0, [1, 2, 3, 4, 6]);
	});
	assert_eq!(twice(&mut tree), [
		vec![
			(6, Prop::Width(Length::Dp(0.))),
			(5, Prop::Width(Length::Dp(100.))),
		],
		vec![]
	]);
	// In flow, 5 could move the frame of 4, so it shows its own width before the layout and the
	// frame of 4 does not move.
	apply(&mut tree, |writer| {
		set(writer, 5, [Prop::Position(Position::Relative)]);
	});
	let own = unfollowed(&mut tree);
	assert_eq!(own, [(5, Prop::Width(Length::Auto))]);
	tree.show(NodeId(5), own[0].1);
	assert_eq!(twice(&mut tree), [vec![], vec![]]);
}

#[test]
fn a_prop_shows_its_own_where_the_frame_is_laid_out_apart_from_it() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Overlay);
		follow(writer, 4, [of_tab(PropId::TranslateX, FrameQuantity::Left)]);
		children(writer, 0, [1, 2, 3, 4]);
	});
	assert_eq!(resolved(&mut tree), []);
}

#[test]
fn of_two_nodes_that_track_one_id_the_last_in_tree_order_is_followed() {
	let mut tree = tabs(true);
	// 4, 30 dp wide, is in the tab 1, so it comes before the tab 2 in tree order, though it is laid
	// out after it.
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Container);
		set(writer, 4, [
			Prop::Width(Length::Dp(30.)),
			Prop::TrackedFrame(Some(TAB)),
		]);
		children(writer, 1, [4]);
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	assert_eq!(resolved(&mut tree), [(3, Prop::Width(Length::Dp(100.)))]);
}

#[test]
fn a_node_laid_out_apart_from_a_prop_takes_no_frame_from_it_though_it_comes_later() {
	let mut tree = tabs(true);
	// 5, in the overlay 4, comes after the tab 2 in tree order.
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Overlay);
		writer.create(NodeId(5), NodeKind::Container);
		set(writer, 5, [
			Prop::Width(Length::Dp(30.)),
			Prop::TrackedFrame(Some(TAB)),
		]);
		children(writer, 4, [5]);
		children(writer, 0, [1, 2, 3, 4]);
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	assert_eq!(resolved(&mut tree), [(3, Prop::Width(Length::Dp(100.)))]);
}

/// [`tabs`] with the overlay 4 declared in the tab 2, holding the container 5, which follows
/// `lengths`.
fn overlay_on_the_tab<const N: usize>(lengths: [FrameLength; N]) -> LayoutTree {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		writer.create(NodeId(4), NodeKind::Overlay);
		writer.create(NodeId(5), NodeKind::Container);
		children(writer, 4, [5]);
		children(writer, 2, [4]);
		follow(writer, 5, lengths);
	});
	tree
}

#[test]
fn a_width_in_an_overlay_follows_the_frame_named_where_the_node_it_is_declared_in_is_laid_out() {
	let mut tree = overlay_on_the_tab([of_tab(PropId::Width, FrameQuantity::Width)]);
	assert_eq!(twice(&mut tree), [
		vec![(5, Prop::Width(Length::Dp(100.)))],
		vec![],
	]);
	assert_eq!(frames(&tree)[5], [0., 0., 200., 0.]);
}

#[test]
fn an_overlay_follows_no_left_edge_outside_it_and_no_width_while_it_holds_a_node_that_an_id_names()
{
	let mut tree = overlay_on_the_tab([
		of_tab(PropId::Width, FrameQuantity::Width),
		of_tab(PropId::TranslateX, FrameQuantity::Left),
		of_tab(PropId::TranslateY, FrameQuantity::Height),
	]);
	apply(&mut tree, |writer| {
		writer.create(NodeId(6), NodeKind::Container);
		set(writer, 6, [Prop::TrackedFrame(Some(FrameId(8)))]);
		children(writer, 4, [5, 6]);
	});
	assert_eq!(resolved(&mut tree), [(
		5,
		Prop::TranslateY(DefiniteLength::Dp(20.))
	)]);
}

#[test]
fn an_overlay_in_a_row_follows_a_frame_in_the_row_once_the_row_is_laid_out() {
	const ROW: FrameId = FrameId(9);
	let mut tree = list_under_a_header();
	// 5, the row 30 dp tall, tracks ROW, and 7, in the overlay 6 declared in it, follows its height.
	apply(&mut tree, |writer| {
		set(writer, 5, [Prop::TrackedFrame(Some(ROW))]);
		writer.create(NodeId(6), NodeKind::Overlay);
		writer.create(NodeId(7), NodeKind::Container);
		children(writer, 6, [7]);
		children(writer, 5, [6]);
		follow(writer, 7, [FrameLength {
			prop: PropId::Height,
			frame: ROW,
			quantity: FrameQuantity::Height,
			scale: 1.,
			offset: 0.,
		}]);
	});
	for (node, prop) in resolved_measuring(&mut tree, text(10.)) {
		tree.show(NodeId(node), prop);
	}
	assert_eq!(resolved_row(&mut tree, 5), [(
		7,
		Prop::Height(Length::Dp(30.))
	)]);
}

#[test]
fn each_row_of_a_list_follows_the_frame_that_its_own_node_names() {
	let mut tree = list(2, 0);
	// Each row holds a container that tracks the id, 40 and 70 dp wide, and then one out of flow
	// that follows it.
	apply(&mut tree, |writer| {
		for (row, tracker, width) in [(1, 3, 40.), (2, 5, 70.)] {
			writer.create(NodeId(tracker), NodeKind::Container);
			writer.create(NodeId(tracker + 1), NodeKind::Container);
			set(writer, tracker, [
				Prop::Width(Length::Dp(width)),
				Prop::TrackedFrame(Some(TAB)),
			]);
			set(writer, tracker + 1, [Prop::Position(Position::Absolute)]);
			follow(writer, tracker + 1, [of_tab(
				PropId::Width,
				FrameQuantity::Width,
			)]);
			children(writer, row, [tracker, tracker + 1]);
		}
	});
	let mut row = |node| {
		tree.compute_row(NodeId(node), 300., no_text);
		let mut shown = Vec::new();
		tree.resolve_frame_lengths(|node, prop| shown.push((node.0, prop)));
		shown
	};
	assert_eq!(row(1), [(4, Prop::Width(Length::Dp(40.)))]);
	assert_eq!(row(2), [(6, Prop::Width(Length::Dp(70.)))]);
}

#[test]
fn a_left_edge_is_where_each_node_is_laid_out_inside_the_nodes_around_it() {
	let mut tree = tabs(true);
	// 4 is 10 dp into the tab 2, and 5 is in the container 3, 30 dp in.
	apply(&mut tree, |writer| {
		for node in [4, 5] {
			writer.create(NodeId(node), NodeKind::Container);
		}
		set(writer, 2, [Prop::PaddingLeft(DefiniteLength::Dp(10.))]);
		set(writer, 4, [Prop::TrackedFrame(Some(FrameId(8)))]);
		children(writer, 2, [4]);
		set(writer, 3, [Prop::InsetLeft(Length::Dp(30.))]);
		follow(writer, 5, [FrameLength {
			frame: FrameId(8),
			..of_tab(PropId::TranslateX, FrameQuantity::Left)
		}]);
		children(writer, 3, [5]);
	});
	assert_eq!(resolved(&mut tree), [(
		5,
		Prop::TranslateX(DefiniteLength::Dp(40.))
	)]);
}

#[test]
fn a_prop_shows_its_own_value_while_no_node_tracks_its_frame_and_once_it_stops_following() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		set(writer, 2, [Prop::TrackedFrame(None)]);
		set(writer, 3, [Prop::InsetLeft(Length::Dp(30.))]);
		follow(writer, 3, [of_tab(PropId::TranslateX, FrameQuantity::Left)]);
	});
	assert_eq!(resolved(&mut tree), []);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::TrackedFrame(Some(TAB))]);
	});
	assert_eq!(resolved(&mut tree), [(
		3,
		Prop::TranslateX(DefiniteLength::Dp(-30.))
	)]);
	apply(&mut tree, |writer| {
		set(writer, 2, [Prop::TrackedFrame(Some(TAB))]);
	});
	assert_eq!(resolved(&mut tree), [(
		3,
		Prop::TranslateX(DefiniteLength::Dp(30.))
	)]);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::TrackedFrame(None)]);
		set(writer, 2, [Prop::TrackedFrame(None)]);
	});
	let own = [(3, Prop::TranslateX(DefiniteLength::Dp(0.)))];
	assert_eq!(unfollowed(&mut tree), own);
	assert_eq!(resolved(&mut tree), []);
	apply(&mut tree, |writer| {
		set(writer, 2, [Prop::TrackedFrame(Some(TAB))]);
	});
	assert_eq!(resolved(&mut tree), [(
		3,
		Prop::TranslateX(DefiniteLength::Dp(30.))
	)]);
	apply(&mut tree, |writer| follow(writer, 3, []));
	assert_eq!(unfollowed(&mut tree), own);
	assert_eq!(resolved(&mut tree), []);
}

#[test]
fn a_prop_that_a_batch_gives_a_value_as_it_stops_following_shows_that_value() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	resolved(&mut tree);
	apply(&mut tree, |writer| {
		set(writer, 3, [Prop::Width(Length::Dp(50.))]);
		follow(writer, 3, []);
	});
	assert_eq!(
		unfollowed(&mut tree),
		[],
		"the host shows the batch's width"
	);
	assert_eq!(resolved(&mut tree), []);
	assert_eq!(frames(&tree)[3], [0., 0., 100., 6.]);
}

#[test]
fn a_prop_that_stops_following_shows_the_value_that_a_batch_gave_it_before_it_followed() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		set(writer, 3, [Prop::Width(Length::Dp(50.))]);
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	assert_eq!(resolved(&mut tree), [(3, Prop::Width(Length::Dp(100.)))]);
	apply(&mut tree, |writer| follow(writer, 3, []));
	assert_eq!(unfollowed(&mut tree), [(3, Prop::Width(Length::Dp(50.)))]);
}

#[test]
fn a_node_made_again_under_the_id_of_one_that_stopped_following_shows_nothing_of_it() {
	let mut tree = tabs(true);
	apply(&mut tree, |writer| {
		set(writer, 3, [Prop::Width(Length::Dp(50.))]);
		follow(writer, 3, [of_tab(PropId::Width, FrameQuantity::Width)]);
	});
	resolved(&mut tree);
	apply(&mut tree, |writer| {
		follow(writer, 3, []);
		children(writer, 0, [1, 2]);
		writer.delete(NodeId(3));
		writer.create(NodeId(3), NodeKind::Container);
		children(writer, 0, [1, 2, 3]);
	});
	assert_eq!(unfollowed(&mut tree), []);
}

#[test]
fn a_length_for_a_prop_that_follows_no_frame_or_a_second_one_for_a_prop_is_refused() {
	let mut tree = tabs(true);
	let margin = try_apply(&mut tree, |writer| {
		follow(writer, 3, [of_tab(
			PropId::MarginTop,
			FrameQuantity::Height,
		)]);
	});
	assert_eq!(
		margin,
		Err(ApplyError::FrameLengthForUnsupportedProp {
			node: NodeId(3),
			prop: PropId::MarginTop,
		})
	);
	let mut tree = tabs(true);
	let twice = try_apply(&mut tree, |writer| {
		let width = of_tab(PropId::Width, FrameQuantity::Width);
		follow(writer, 3, [width, width]);
	});
	assert_eq!(
		twice,
		Err(ApplyError::TwoFrameLengthsForProp {
			node: NodeId(3),
			prop: PropId::Width,
		})
	);
	for prop in [PropId::Width, PropId::Height, PropId::PaddingLeft] {
		let mut tree = tabs(true);
		let from_left = try_apply(&mut tree, |writer| {
			follow(writer, 3, [of_tab(prop, FrameQuantity::Left)]);
		});
		assert_eq!(
			from_left,
			Err(ApplyError::SizeFromFrameLeft {
				node: NodeId(3),
				prop,
			})
		);
	}
}
