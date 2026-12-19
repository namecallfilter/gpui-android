use std::cell::Cell;

use gpui_android_layout::{Constraint, LayoutTree, MeasureCache, Size};
use gpui_android_wire::{
	DefiniteLength, Display, FlexDirection, Length, NodeId, NodeKind, Prop, TextRange,
};

use crate::support::{SCREEN, apply, children, frames, set};

/// Simulates `TextNodeView.measure` on Android: wraps at `floor(max_width)`, ignores `height`
/// constraints, and treats `MinContent`/`MaxContent` identically as unbounded.
fn android_text(
	unbroken_width: f32, line_height: f32, wrap: bool,
) -> impl Fn(Constraint) -> Size<f32> {
	move |width| {
		let max_w = match width {
			Constraint::Exactly(w) | Constraint::AtMost(w) => w.floor(),
			Constraint::MinContent | Constraint::MaxContent => f32::INFINITY,
		};
		let measured_w = if wrap && max_w <= unbroken_width {
			max_w
		} else {
			unbroken_width
		};
		let lines = if measured_w > 0. {
			(unbroken_width / measured_w).ceil().max(1.)
		} else {
			1.
		};
		Size {
			width: measured_w,
			height: lines * line_height,
		}
	}
}

#[test]
fn text_measure_cache_reuses_compute_size_during_perform_layout_and_cuts_calls_by_half() {
	let build = || {
		let mut tree = LayoutTree::new(1.);
		apply(&mut tree, |writer| {
			writer.create(NodeId(0), NodeKind::Container);
			set(writer, 0, [
				Prop::Display(Display::Flex),
				Prop::FlexDirection(FlexDirection::Column),
				Prop::Width(Length::Dp(360.)),
			]);
			let mut row_ids = Vec::new();
			let mut next = 1_u32;
			for _ in 0..10 {
				let row = NodeId(next);
				let short_label = NodeId(next + 1);
				let wrapping_body = NodeId(next + 2);
				next += 3;
				writer.create(row, NodeKind::Container);
				set(writer, row.0, [
					Prop::Display(Display::Flex),
					Prop::FlexDirection(FlexDirection::Row),
					Prop::PaddingLeft(DefiniteLength::Dp(12.)),
					Prop::PaddingRight(DefiniteLength::Dp(12.)),
				]);
				writer.create(short_label, NodeKind::Text);
				writer.create(wrapping_body, NodeKind::Text);
				set(writer, wrapping_body.0, [
					Prop::FlexGrow(1.),
					Prop::FlexShrink(1.),
				]);
				writer.set_children(row, &[short_label, wrapping_body]);
				row_ids.push(row);
			}
			writer.set_children(NodeId(0), &row_ids);
			writer.set_root(NodeId(0));
		});
		tree
	};

	let measure_fn = |node: NodeId, constraints: Size<Constraint>| {
		if node.0 % 3 == 2 {
			android_text(80., 20., true)(constraints.width)
		} else {
			android_text(720., 20., true)(constraints.width)
		}
	};

	let mut uncached_tree = build();
	let uncached_calls = Cell::new(0_usize);
	uncached_tree.compute(SCREEN, |node, constraints| {
		uncached_calls.set(uncached_calls.get() + 1);
		measure_fn(node, constraints)
	});

	let mut cached_tree = build();
	let mut cache = MeasureCache::new();
	let cached_calls = Cell::new(0_usize);
	cached_tree.compute_measured(SCREEN, |node, constraints| {
		cache.measure(node, constraints, |id, constraints| {
			cached_calls.set(cached_calls.get() + 1);
			measure_fn(id, constraints)
		})
	});

	assert_eq!(frames(&cached_tree), frames(&uncached_tree));
	assert!(
		cached_calls.get() * 2 <= uncached_calls.get(),
		"expected at least 50% fewer measure calls: cached={}, uncached={}",
		cached_calls.get(),
		uncached_calls.get()
	);
}

#[test]
fn unbounded_text_measurement_serves_wider_finite_widths_and_remeasures_narrower_ones() {
	let mut cache = MeasureCache::new();
	let calls = Cell::new(0_usize);
	let node = gpui_android_layout::MeasuredNode {
		id: NodeId(0),
		kind: NodeKind::Text,
		version: 1,
	};
	let measure = |_id: NodeId, c: Size<Constraint>| {
		calls.set(calls.get() + 1);
		android_text(120., 20., true)(c.width)
	};

	// Unbounded call caches unbroken width = 120.
	let s0 = cache.measure(
		node,
		Size {
			width: Constraint::MaxContent,
			height: Constraint::MaxContent,
		},
		measure,
	);
	assert_eq!(s0, Size {
		width: 120.,
		height: 20.
	});
	assert_eq!(calls.get(), 1);

	// MinContent, AtMost(400.7), Exactly(120.9) all reuse the unbounded entry.
	for width in [
		Constraint::MinContent,
		Constraint::AtMost(400.7),
		Constraint::Exactly(120.9),
	] {
		let s = cache.measure(
			node,
			Size {
				width,
				height: Constraint::AtMost(800.),
			},
			measure,
		);
		assert_eq!(s, s0);
	}
	assert_eq!(calls.get(), 1);

	// Narrower width wraps and triggers one measure, then PerformLayout reuses it.
	let wrapped = cache.measure(
		node,
		Size {
			width: Constraint::AtMost(60.4),
			height: Constraint::MaxContent,
		},
		measure,
	);
	assert_eq!(wrapped, Size {
		width: 60.,
		height: 40.
	});
	assert_eq!(calls.get(), 2);

	let performed = cache.measure(
		node,
		Size {
			width: Constraint::Exactly(60.9),
			height: Constraint::AtMost(500.),
		},
		measure,
	);
	assert_eq!(performed, wrapped);
	assert_eq!(calls.get(), 2);
}

#[test]
fn non_wrapping_text_does_not_misclassify_overflowing_width_as_unbounded() {
	let mut cache = MeasureCache::new();
	let calls = Cell::new(0_usize);
	let node = gpui_android_layout::MeasuredNode {
		id: NodeId(0),
		kind: NodeKind::Text,
		version: 1,
	};
	let measure = |_id: NodeId, c: Size<Constraint>| {
		calls.set(calls.get() + 1);
		android_text(200., 20., false)(c.width)
	};

	let first = cache.measure(
		node,
		Size {
			width: Constraint::AtMost(50.),
			height: Constraint::MaxContent,
		},
		measure,
	);
	assert_eq!(first, Size {
		width: 200.,
		height: 20.
	});
	assert_eq!(calls.get(), 1);

	// Exact same floored width hits; different width misses without crashing or corrupting.
	let second = cache.measure(
		node,
		Size {
			width: Constraint::Exactly(50.8),
			height: Constraint::MaxContent,
		},
		measure,
	);
	assert_eq!(second, first);
	assert_eq!(calls.get(), 1);
}

#[test]
fn content_props_set_text_measure_again_and_node_reuse_invalidate_cache() {
	let mut tree = LayoutTree::new(1.);
	let mut cache = MeasureCache::new();
	apply(&mut tree, |writer| {
		writer.create(NodeId(0), NodeKind::Container);
		set(writer, 0, [Prop::Width(Length::Dp(200.))]);
		writer.create(NodeId(1), NodeKind::Text);
		writer.create(NodeId(2), NodeKind::TextInput);
		writer.create(NodeId(3), NodeKind::NativeView);
		children(writer, 0, [1, 2, 3]);
		writer.set_root(NodeId(0));
	});

	let text_h = Cell::new(20.);
	let input_h = Cell::new(30.);
	let native_h = Cell::new(40.);
	let measure = |id: NodeId, _c: Size<Constraint>| match id {
		NodeId(1) => Size {
			width: 100.,
			height: text_h.get(),
		},
		NodeId(2) => Size {
			width: 100.,
			height: input_h.get(),
		},
		NodeId(3) => Size {
			width: 100.,
			height: native_h.get(),
		},
		_ => unreachable!(),
	};

	tree.compute_measured(SCREEN, |node, c| cache.measure(node, c, measure));
	assert_eq!(frames(&tree)[1][3], 20.);
	assert_eq!(frames(&tree)[2][3], 30.);
	assert_eq!(frames(&tree)[3][3], 40.);

	// Changing Text content prop invalidates node 1 only.
	text_h.set(45.);
	apply(&mut tree, |writer| {
		set(writer, 1, [Prop::LineClamp(Some(2))]);
	});
	tree.compute_measured(SCREEN, |node, c| cache.measure(node, c, measure));
	assert_eq!(frames(&tree)[1][3], 45.);

	// SetText invalidates TextInput node 2.
	input_h.set(60.);
	apply(&mut tree, |writer| {
		writer.set_text(NodeId(2), 1, true, "updated", TextRange {
			start: 0,
			end: 0,
		});
	});
	tree.compute_measured(SCREEN, |node, c| cache.measure(node, c, measure));
	assert_eq!(frames(&tree)[2][3], 60.);

	// measure_again invalidates NativeView node 3.
	native_h.set(75.);
	tree.measure_again(NodeId(3));
	tree.compute_measured(SCREEN, |node, c| cache.measure(node, c, measure));
	assert_eq!(frames(&tree)[3][3], 75.);

	// Deleting and recreating NodeId(1) gets a fresh content version and invalidates old entries.
	text_h.set(90.);
	apply(&mut tree, |writer| {
		children(writer, 0, [2, 3]);
		writer.delete(NodeId(1));
		writer.create(NodeId(1), NodeKind::Text);
		children(writer, 0, [1, 2, 3]);
	});
	tree.compute_measured(SCREEN, |node, c| cache.measure(node, c, measure));
	assert_eq!(frames(&tree)[1][3], 90.);
}

#[test]
fn native_view_cache_distinguishes_width_and_height_measure_specs() {
	let mut cache = MeasureCache::new();
	let calls = Cell::new(0_usize);
	let node = gpui_android_layout::MeasuredNode {
		id: NodeId(5),
		kind: NodeKind::NativeView,
		version: 7,
	};
	let measure = |_id: NodeId, c: Size<Constraint>| {
		calls.set(calls.get() + 1);
		let w = match c.width {
			Constraint::Exactly(w) => w,
			Constraint::AtMost(w) => w.min(100.),
			Constraint::MinContent | Constraint::MaxContent => 80.,
		};
		let h = match c.height {
			Constraint::Exactly(h) => h,
			Constraint::AtMost(h) => h.min(50.),
			Constraint::MinContent | Constraint::MaxContent => 30.,
		};
		Size {
			width: w,
			height: h,
		}
	};

	let a = cache.measure(
		node,
		Size {
			width: Constraint::AtMost(200.),
			height: Constraint::AtMost(100.),
		},
		measure,
	);
	let b = cache.measure(
		node,
		Size {
			width: Constraint::Exactly(200.),
			height: Constraint::AtMost(100.),
		},
		measure,
	);
	let c = cache.measure(
		node,
		Size {
			width: Constraint::AtMost(200.),
			height: Constraint::Exactly(100.),
		},
		measure,
	);
	assert_ne!(a, b);
	assert_ne!(a, c);
	assert_eq!(calls.get(), 3);

	// Same normalized modes and integer sizes hit.
	let b_again = cache.measure(
		node,
		Size {
			width: Constraint::Exactly(200.4),
			height: Constraint::AtMost(100.9),
		},
		measure,
	);
	assert_eq!(b_again, b);
	assert_eq!(calls.get(), 3);
}
