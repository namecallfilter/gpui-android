use gpui_android_wire::{NodeId, NodeKind};

use crate::geometry::{Constraint, Size};

/// Identifies a measured node and its content revision, which advances whenever content-affecting
/// props, text, or [`LayoutTree::measure_again`](crate::LayoutTree::measure_again) invalidate its
/// measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeasuredNode {
	pub id: NodeId,
	pub kind: NodeKind,
	pub version: u64,
}

/// Number of exact normalized measurements kept per node alongside any cached unbounded text size.
const CACHE_ENTRIES: usize = 4;

/// Smallest integer not exactly representable in `f32` (`2^24`).
const EXACT_F32_INT_LIMIT: f32 = 16_777_216.0;

/// Smallest power of two above `i32::MAX` (`2^31`), where Kotlin's `Float.toInt()` saturates to
/// `Int.MAX_VALUE`.
const I32_OVERFLOW_F32: f32 = 2_147_483_648.0;

/// Rust-side normalized measurement cache for Android `GpuiView.measureNode` callbacks.
///
/// Keyed on each node's [`MeasuredNode::version`] and the normalized inputs that Android's view
/// measurement actually reads (`floor(max_width)` for `Text` and `TextInput`; both `MeasureSpec`
/// modes and integer sizes for `NativeView`). Reuses `ComputeSize` measurements during
/// `PerformLayout` and across unchanged relayouts, and reuses unbounded `Text` sizes whenever a
/// finite width constraint is at least the unbroken text width.
#[derive(Debug, Default)]
pub struct MeasureCache {
	nodes: Vec<NodeCache>,
}

#[derive(Debug, Default)]
struct NodeCache {
	version: u64,
	/// Cached result for an unbounded `NodeKind::Text` measurement when its measured width is an
	/// exact integer pixel count.
	unbounded: Option<UnboundedText>,
	entries: [Option<MeasureEntry>; CACHE_ENTRIES],
	next_slot: u8,
}

#[derive(Debug, Clone, Copy)]
struct UnboundedText {
	width_px: u32,
	size: Size<f32>,
}

#[derive(Debug, Clone, Copy)]
struct MeasureEntry {
	key: MeasureKey,
	size: Size<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeasureKey {
	/// Floored maximum width in pixels, or `None` when unconstrained, for `Text` and `TextInput`.
	Width(Option<u32>),
	/// Full Android `MeasureSpec` pair for `NativeView`.
	Spec { width: SpecAxis, height: SpecAxis },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpecAxis {
	mode: SpecMode,
	px: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpecMode {
	Unspecified,
	Exactly,
	AtMost,
}

impl MeasureCache {
	/// Creates an empty measurement cache.
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// Measures `node` under `constraints`, returning a cached size when `node.version` and the
	/// normalized measurement inputs match a prior call.
	pub fn measure(
		&mut self, node: MeasuredNode, constraints: Size<Constraint>,
		measure: impl FnOnce(NodeId, Size<Constraint>) -> Size<f32>,
	) -> Size<f32> {
		match node.kind {
			NodeKind::Text => self.measure_text(node, constraints, measure),
			NodeKind::TextInput => {
				let key = MeasureKey::Width(normalize_max_width(constraints.width));
				self.measure_exact(node, key, constraints, measure)
			}
			NodeKind::NativeView => {
				let key = MeasureKey::Spec {
					width: normalize_spec(constraints.width),
					height: normalize_spec(constraints.height),
				};
				self.measure_exact(node, key, constraints, measure)
			}
			NodeKind::Container
			| NodeKind::ScrollX
			| NodeKind::ScrollY
			| NodeKind::List
			| NodeKind::Image
			| NodeKind::Svg
			| NodeKind::Overlay
			| NodeKind::Canvas => measure(node.id, constraints),
		}
	}

	fn measure_text(
		&mut self, node: MeasuredNode, constraints: Size<Constraint>,
		measure: impl FnOnce(NodeId, Size<Constraint>) -> Size<f32>,
	) -> Size<f32> {
		let max_width = normalize_max_width(constraints.width);
		let slot = self.slot_mut(node.id, node.version);
		if let Some(unbounded) = slot.unbounded
			&& max_width.is_none_or(|width| width >= unbounded.width_px)
		{
			return unbounded.size;
		}
		let key = MeasureKey::Width(max_width);
		if let Some(size) = slot.find(key) {
			return size;
		}
		let size = measure(node.id, constraints);
		match (max_width, exact_int_px(size.width)) {
			(None, Some(width_px)) => {
				slot.unbounded = Some(UnboundedText { width_px, size });
			}
			// `TextNodeView.measure` returns `unbroken()` whenever the result is strictly narrower
			// than `floor(max_width)`, so that measurement is also valid for every wider bound.
			(Some(bound), Some(width_px)) if width_px < bound => {
				slot.unbounded = Some(UnboundedText { width_px, size });
			}
			_ => slot.insert(key, size),
		}
		size
	}

	fn measure_exact(
		&mut self, node: MeasuredNode, key: MeasureKey, constraints: Size<Constraint>,
		measure: impl FnOnce(NodeId, Size<Constraint>) -> Size<f32>,
	) -> Size<f32> {
		let slot = self.slot_mut(node.id, node.version);
		if let Some(size) = slot.find(key) {
			return size;
		}
		let size = measure(node.id, constraints);
		slot.insert(key, size);
		size
	}

	fn slot_mut(&mut self, id: NodeId, version: u64) -> &mut NodeCache {
		let index =
			usize::try_from(id.0).expect("a `u32` fits in `usize` on every supported target");
		if self.nodes.len() <= index {
			self.nodes.resize_with(index + 1, NodeCache::default);
		}
		let slot = &mut self.nodes[index];
		if slot.version != version {
			slot.reset(version);
		}
		slot
	}
}

impl NodeCache {
	fn reset(&mut self, version: u64) {
		self.version = version;
		self.unbounded = None;
		self.entries = [None; CACHE_ENTRIES];
		self.next_slot = 0;
	}

	fn find(&self, key: MeasureKey) -> Option<Size<f32>> {
		self.entries
			.iter()
			.flatten()
			.find(|entry| entry.key == key)
			.map(|entry| entry.size)
	}

	fn insert(&mut self, key: MeasureKey, size: Size<f32>) {
		let slot = usize::from(self.next_slot);
		self.entries[slot] = Some(MeasureEntry { key, size });
		self.next_slot = u8::try_from((slot + 1) % CACHE_ENTRIES).expect("fits in u8");
	}
}

fn normalize_max_width(constraint: Constraint) -> Option<u32> {
	match constraint {
		Constraint::MinContent | Constraint::MaxContent => None,
		Constraint::Exactly(width) | Constraint::AtMost(width) => {
			if !width.is_finite() || width >= I32_OVERFLOW_F32 {
				None
			} else {
				Some(non_negative_f32_to_u32(width.max(0.0).floor()))
			}
		}
	}
}

fn normalize_spec(constraint: Constraint) -> SpecAxis {
	match constraint {
		Constraint::MinContent | Constraint::MaxContent => SpecAxis {
			mode: SpecMode::Unspecified,
			px: 0,
		},
		Constraint::Exactly(length) => SpecAxis {
			mode: SpecMode::Exactly,
			px: trunc_px(length),
		},
		Constraint::AtMost(length) => SpecAxis {
			mode: SpecMode::AtMost,
			px: trunc_px(length),
		},
	}
}

fn trunc_px(length: f32) -> u32 {
	if !length.is_finite() || length >= I32_OVERFLOW_F32 {
		i32::MAX.cast_unsigned()
	} else {
		non_negative_f32_to_u32(length.max(0.0).trunc())
	}
}

fn exact_int_px(width: f32) -> Option<u32> {
	if (0.0..EXACT_F32_INT_LIMIT).contains(&width) && width.fract() == 0.0 {
		Some(non_negative_f32_to_u32(width))
	} else {
		None
	}
}

fn non_negative_f32_to_u32(value: f32) -> u32 {
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "callers pass a finite, integral, non-negative float below 2^31"
	)]
	{
		value as u32
	}
}
