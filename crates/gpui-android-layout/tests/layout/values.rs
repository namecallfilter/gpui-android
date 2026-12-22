use gpui_android_layout::{ApplyError, LayoutTree};
use gpui_android_wire::{
	Axis, BatchWriter, Binding, ContentScroll, Drag, DragKind, MappingBuf, NodeId, NodeKind, Pinch,
	Prop, PropChange, PropId, SnapPoints, StopsBuf, TravelUnit, ValueId, ValueIds, ValueIdsBuf,
	ValueSource,
};

use crate::support::{apply, children, set, spring, try_apply, two_children};

fn fade() -> MappingBuf {
	let mut stops = StopsBuf::new(0., Prop::Opacity(0.));
	stops.push(1., Prop::Opacity(1.));
	MappingBuf::Stops(stops)
}

/// Binds the opacity of `node` to `value`.
fn bind(writer: &mut BatchWriter, node: u32, value: u32) {
	let fade = fade();
	writer.set_props(NodeId(node), [PropChange::Bind(Binding {
		value: ValueId(value),
		mapping: fade.as_mapping(),
	})]);
}

/// The tree of [`two_children`] with value 1, which node 1's opacity is bound to.
pub(crate) fn bound() -> LayoutTree {
	let mut tree = two_children();
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(1), 0., ValueSource::Free);
		bind(writer, 1, 1);
	});
	tree
}

#[test]
fn a_value_is_bound_set_and_deleted_once_nothing_is_bound_to_it() {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		writer.set_value(ValueId(1), 0.5);
		writer.observe_value(ValueId(1), true);
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::Opacity)]);
		writer.delete_value(ValueId(1));
	});
	assert_eq!(
		try_apply(&mut tree, |writer| writer.set_value(ValueId(1), 0.)),
		Err(ApplyError::ValueMissing { value: ValueId(1) })
	);
}

#[test]
fn a_value_is_free_to_delete_once_its_node_is_deleted_or_its_prop_set() {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		writer.set_children(NodeId(0), &[NodeId(2)]);
		writer.delete(NodeId(1));
		writer.delete_value(ValueId(1));
	});
	let mut tree = bound();
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::Opacity(0.5)]);
		writer.delete_value(ValueId(1));
	});
}

#[test]
fn a_value_that_a_prop_is_still_bound_to_is_not_deleted() {
	let mut tree = bound();
	assert_eq!(
		try_apply(&mut tree, |writer| {
			writer.create_value(ValueId(2), 0., ValueSource::Free);
			// The binding to value 1 is replaced, and another prop is bound to it.
			bind(writer, 1, 2);
			writer.set_props(NodeId(2), [PropChange::Bind(Binding {
				value: ValueId(1),
				mapping: MappingBuf::HiddenAt(1.).as_mapping(),
			})]);
			writer.delete_value(ValueId(1));
		}),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(1) })
	);
}

#[test]
fn a_batch_that_names_a_value_wrongly_is_refused() {
	let missing = Err(ApplyError::ValueMissing { value: ValueId(2) });
	assert_eq!(
		try_apply(&mut bound(), |writer| bind(writer, 2, 2)),
		missing
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| press(writer, 2, &[2])),
		missing
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| writer
			.observe_value(ValueId(2), true)),
		missing
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| writer.delete_value(ValueId(2))),
		missing
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| writer.animate_value(
			ValueId(2),
			1,
			1.,
			spring()
		)),
		missing
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| {
			writer.create_value(ValueId(1), 0., ValueSource::Free);
		}),
		Err(ApplyError::ValueReused { value: ValueId(1) }),
		"a value is not created twice"
	);
	apply(&mut bound(), |writer| {
		writer.create_value(ValueId(0), 0., ValueSource::Free);
	});
}

fn ids(values: &[u32]) -> ValueIdsBuf {
	let mut ids = ValueIdsBuf::default();
	for &value in values {
		ids.push(&ValueId(value));
	}
	ids
}

/// Has the scrolls of `node` move `values`.
fn link(writer: &mut BatchWriter, node: u32, values: &[u32]) {
	set(writer, node, [Prop::ScrollValues(ids(values).as_records())]);
}

/// Has `node` press `values`.
fn press(writer: &mut BatchWriter, node: u32, values: &[u32]) {
	set(writer, node, [Prop::PressValues(ids(values).as_records())]);
}

/// The tree of [`bound`] with values 2 and 3, which the scrolls of node 2 move.
fn scroll_linked() -> LayoutTree {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(2), 0., ValueSource::ScrollOffset {
			axis: Axis::Vertical,
		});
		writer.create_value(ValueId(3), 0., ValueSource::ScrollMovement {
			axis: Axis::Vertical,
			min: 0.,
			max: 56.,
		});
		link(writer, 2, &[2, 3]);
	});
	tree
}

#[test]
fn a_value_that_a_node_s_scrolls_move_is_deleted_once_no_node_names_it() {
	assert_eq!(
		try_apply(&mut scroll_linked(), |writer| {
			link(writer, 2, &[3]);
			writer.delete_value(ValueId(2));
			writer.delete_value(ValueId(3));
		}),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(3) })
	);
	let mut tree = scroll_linked();
	apply(&mut tree, |writer| {
		link(writer, 2, &[3]);
		writer.delete_value(ValueId(2));
	});
	apply(&mut tree, |writer| {
		writer.set_props(NodeId(2), [PropChange::Reset(PropId::ScrollValues)]);
		writer.delete_value(ValueId(3));
	});
}

#[test]
fn a_node_s_scrolls_move_only_scroll_linked_values() {
	assert_eq!(
		try_apply(&mut bound(), |writer| link(writer, 2, &[1])),
		Err(ApplyError::ValueNotScrollLinked { value: ValueId(1) })
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| link(writer, 2, &[2])),
		Err(ApplyError::ValueMissing { value: ValueId(2) })
	);
}

/// The tree of [`bound`] with value 2, which nodes 1 and 2 both press.
fn press_linked() -> LayoutTree {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(2), 0., ValueSource::Pressed {
			press: spring(),
			release: spring(),
		});
		press(writer, 1, &[2]);
		press(writer, 2, &[2]);
	});
	tree
}

#[test]
fn a_value_that_nodes_press_is_deleted_once_no_node_names_it() {
	assert_eq!(
		try_apply(&mut press_linked(), |writer| {
			writer.set_props(NodeId(1), [PropChange::Reset(PropId::PressValues)]);
			writer.delete_value(ValueId(2));
		}),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(2) })
	);
	apply(&mut press_linked(), |writer| {
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::PressValues)]);
		press(writer, 2, &[]);
		writer.delete_value(ValueId(2));
	});
}

#[test]
fn a_node_presses_only_press_linked_values_and_its_scrolls_move_none() {
	assert_eq!(
		try_apply(&mut bound(), |writer| press(writer, 2, &[1])),
		Err(ApplyError::ValueNotPressLinked { value: ValueId(1) })
	);
	assert_eq!(
		try_apply(&mut scroll_linked(), |writer| press(writer, 1, &[2])),
		Err(ApplyError::ValueNotPressLinked { value: ValueId(2) })
	);
	assert_eq!(
		try_apply(&mut press_linked(), |writer| {
			let mut values = ValueIdsBuf::default();
			values.push(&ValueId(1));
			let presses = Prop::ListRefreshPresses(values.as_records());
			writer.set_props(NodeId(1), [PropChange::Set(presses)]);
		}),
		Err(ApplyError::ValueNotPressLinked { value: ValueId(1) })
	);
	assert_eq!(
		try_apply(&mut press_linked(), |writer| link(writer, 2, &[2])),
		Err(ApplyError::ValueNotScrollLinked { value: ValueId(2) })
	);
}

/// Has `node` drag `value` along `axis`, letting content in it scroll at `scrolls_content_at`.
fn drag(
	writer: &mut BatchWriter, node: u32, value: u32, axis: Axis, scrolls_content_at: ContentScroll,
) {
	let drag = drag_of(value, axis, scrolls_content_at);
	set(writer, node, [Prop::Drag(Some(drag))]);
}

fn drag_of(value: u32, axis: Axis, scrolls_content_at: ContentScroll) -> Drag<'static> {
	Drag {
		kind: DragKind::Movement,
		axis,
		value: ValueId(value),
		min: 0.,
		max: 1.,
		travel_unit: TravelUnit::OwnSize,
		travel: 1.,
		snap_points: SnapPoints::NONE,
		settle: spring(),
		scrolls_content_at,
		presses: ValueIds::NONE,
		velocity_threshold: None,
		positional_threshold: None,
		coast: None,
		after_long_press: false,
	}
}

/// The tree of [`bound`] with node 2 dragging value 1, and node 1's opacity no longer bound to it.
fn dragged() -> LayoutTree {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		drag(writer, 2, 1, Axis::Vertical, ContentScroll::Never);
		writer.set_props(NodeId(1), [PropChange::Reset(PropId::Opacity)]);
	});
	tree
}

#[test]
fn a_value_that_a_node_drags_is_deleted_once_no_node_drags_it() {
	assert_eq!(
		try_apply(&mut dragged(), |writer| writer.delete_value(ValueId(1))),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(1) })
	);
	apply(&mut dragged(), |writer| {
		set(writer, 2, [Prop::Drag(None)]);
		writer.delete_value(ValueId(1));
	});
}

#[test]
fn a_node_drags_a_free_value_across_another_until_it_no_longer_does() {
	let across = |writer: &mut BatchWriter, value| {
		let drag = drag_of(value, Axis::Horizontal, ContentScroll::Never);
		set(writer, 2, [Prop::DragAcross(Some(drag))]);
	};
	assert_eq!(
		try_apply(&mut scroll_linked(), |writer| across(writer, 2)),
		Err(ApplyError::ValueNotFree { value: ValueId(2) })
	);
	let both = || {
		let mut tree = dragged();
		apply(&mut tree, |writer| {
			writer.create_value(ValueId(2), 0., ValueSource::Free);
			across(writer, 2);
		});
		tree
	};
	for value in [1, 2] {
		assert_eq!(
			try_apply(&mut both(), |writer| writer.delete_value(ValueId(value))),
			Err(ApplyError::ValueDeletedInUse {
				value: ValueId(value)
			})
		);
	}
	apply(&mut both(), |writer| {
		set(writer, 2, [Prop::DragAcross(None)]);
		writer.delete_value(ValueId(2));
	});
}

#[test]
fn a_node_pinches_free_values_until_it_no_longer_does() {
	let pinch = |writer: &mut BatchWriter, values: [u32; 2]| {
		let [scale, rotation] = values.map(|value| Some(ValueId(value)));
		let pinch = Pinch {
			scale,
			min_scale: 1.,
			max_scale: 8.,
			rotation,
			pan_x: None,
			pan_y: None,
			min_pan_x: f32::NEG_INFINITY,
			max_pan_x: f32::INFINITY,
			min_pan_y: f32::NEG_INFINITY,
			max_pan_y: f32::INFINITY,
			coast: None,
		};
		set(writer, 2, [Prop::Pinch(Some(pinch))]);
	};
	assert_eq!(
		try_apply(&mut scroll_linked(), |writer| pinch(writer, [1, 2])),
		Err(ApplyError::ValueNotFree { value: ValueId(2) })
	);
	let pinched = || {
		let mut tree = dragged();
		apply(&mut tree, |writer| {
			writer.create_value(ValueId(2), 0., ValueSource::Free);
			writer.create_value(ValueId(3), 0., ValueSource::Free);
			pinch(writer, [2, 3]);
		});
		tree
	};
	for value in [2, 3] {
		assert_eq!(
			try_apply(&mut pinched(), |writer| writer.delete_value(ValueId(value))),
			Err(ApplyError::ValueDeletedInUse {
				value: ValueId(value)
			})
		);
	}
	apply(&mut pinched(), |writer| {
		set(writer, 2, [Prop::Pinch(None)]);
		writer.delete_value(ValueId(2));
		writer.delete_value(ValueId(3));
	});
}

#[test]
fn a_node_drags_only_a_free_value() {
	assert_eq!(
		try_apply(&mut scroll_linked(), |writer| drag(
			writer,
			1,
			2,
			Axis::Vertical,
			ContentScroll::Never
		)),
		Err(ApplyError::ValueNotFree { value: ValueId(2) })
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| drag(
			writer,
			2,
			2,
			Axis::Vertical,
			ContentScroll::Never
		)),
		Err(ApplyError::ValueMissing { value: ValueId(2) })
	);
}

/// The tree of [`bound`] with value 2, which the back gesture of node 2 moves.
fn back_linked() -> LayoutTree {
	let mut tree = bound();
	apply(&mut tree, |writer| {
		writer.create_value(ValueId(2), 0., ValueSource::Back { settle: spring() });
		set(writer, 2, [
			Prop::BackHandler(Some(1)),
			Prop::BackValue(Some(ValueId(2))),
		]);
	});
	tree
}

#[test]
fn a_value_that_a_node_s_back_gesture_moves_is_deleted_once_no_node_names_it() {
	assert_eq!(
		try_apply(&mut back_linked(), |writer| writer.delete_value(ValueId(2))),
		Err(ApplyError::ValueDeletedInUse { value: ValueId(2) })
	);
	apply(&mut back_linked(), |writer| {
		set(writer, 2, [Prop::BackValue(None)]);
		writer.delete_value(ValueId(2));
	});
}

#[test]
fn a_node_s_back_gesture_moves_only_a_back_linked_value() {
	assert_eq!(
		try_apply(&mut bound(), |writer| set(writer, 2, [Prop::BackValue(
			Some(ValueId(1))
		)])),
		Err(ApplyError::ValueNotBackLinked { value: ValueId(1) })
	);
	assert_eq!(
		try_apply(&mut bound(), |writer| set(writer, 2, [Prop::BackValue(
			Some(ValueId(2))
		)])),
		Err(ApplyError::ValueMissing { value: ValueId(2) })
	);
}

#[test]
fn only_a_node_that_does_not_scroll_itself_lets_content_in_it_scroll_at_a_bound_of_its_drag() {
	let with_child = |kind| {
		let mut tree = bound();
		apply(&mut tree, |writer| {
			writer.create(NodeId(3), kind);
			children(writer, 0, [1, 2, 3]);
		});
		tree
	};
	for kind in [NodeKind::ScrollX, NodeKind::ScrollY, NodeKind::List] {
		assert_eq!(
			try_apply(&mut with_child(kind), |writer| {
				drag(writer, 3, 1, Axis::Vertical, ContentScroll::Start);
			}),
			Err(ApplyError::ContentBoundOnScroll {
				node: NodeId(3),
				kind
			}),
			"a {kind:?} scrolls its content itself"
		);
		apply(&mut with_child(kind), |writer| {
			drag(writer, 3, 1, Axis::Vertical, ContentScroll::Never);
		});
	}
	apply(&mut with_child(NodeKind::Container), |writer| {
		drag(writer, 3, 1, Axis::Vertical, ContentScroll::End);
	});
}

#[test]
fn a_drag_along_either_axis_lets_content_in_its_node_scroll_at_a_bound() {
	for axis in [Axis::Horizontal, Axis::Vertical] {
		for at in [ContentScroll::Start, ContentScroll::End] {
			apply(&mut bound(), |writer| {
				drag(writer, 2, 1, axis, at);
			});
		}
	}
}
