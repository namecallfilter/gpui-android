//! The window size classes that Material's adaptive layouts change at.

use gpui::{Pixels, Size, Window, px};

const MEDIUM_WIDTH: f32 = 600.;
const EXPANDED_WIDTH: f32 = 840.;
const MEDIUM_HEIGHT: f32 = 480.;
const EXPANDED_HEIGHT: f32 = 900.;

/// How wide or how tall a window is, in Material's terms: from the smallest to the largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
	/// Under 600 dp wide, as a phone held upright is, or under 480 dp tall, as one held sideways
	/// is.
	Compact,
	/// From 600 dp wide, as a small tablet or an unfolded phone held upright is, to under 840 dp,
	/// or from 480 dp tall to under 900 dp.
	Medium,
	/// 840 dp wide or wider, as a tablet held sideways is, or 900 dp tall or taller.
	Expanded,
}

/// [Material Design window size classes](https://m3.material.io/foundations/layout/applying-layout/window-size-classes):
/// how wide and how tall a window is, which an adaptive layout changes at, as Material's
/// navigation bar gives way to a rail once the window is not compact.
///
/// It is the version 1 breakpoints of `androidx.window`'s `WindowSizeClass`, which Compose's
/// adaptive layouts take: Material's large and extra-large widths count as expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowSizeClass {
	/// How wide the window is.
	pub width: SizeClass,
	/// How tall the window is.
	pub height: SizeClass,
}

impl WindowSizeClass {
	/// The classes of the host's view, which the root view fills. Every view is rendered again
	/// when its size changes, so a view that renders with this follows the window as it is
	/// resized, folded or turned. A view that the host has not laid out yet is compact.
	#[must_use]
	pub fn of(window: &Window) -> Self {
		Self::from_size(window.viewport_size())
	}

	/// The classes of a window `size` large, in dp.
	#[must_use]
	pub fn from_size(size: Size<Pixels>) -> Self {
		Self {
			width: class(size.width, MEDIUM_WIDTH, EXPANDED_WIDTH),
			height: class(size.height, MEDIUM_HEIGHT, EXPANDED_HEIGHT),
		}
	}
}

fn class(length: Pixels, medium: f32, expanded: f32) -> SizeClass {
	if length >= px(expanded) {
		SizeClass::Expanded
	} else if length >= px(medium) {
		SizeClass::Medium
	} else {
		SizeClass::Compact
	}
}

#[cfg(test)]
mod tests {
	use gpui::size;

	use super::*;

	#[test]
	fn a_window_is_in_the_class_whose_breakpoint_it_reaches() {
		let at = |width: f32, height: f32| WindowSizeClass::from_size(size(px(width), px(height)));
		assert_eq!(at(599.9, 479.9), WindowSizeClass {
			width: SizeClass::Compact,
			height: SizeClass::Compact,
		});
		assert_eq!(at(600., 480.), WindowSizeClass {
			width: SizeClass::Medium,
			height: SizeClass::Medium,
		});
		assert_eq!(at(840., 900.), WindowSizeClass {
			width: SizeClass::Expanded,
			height: SizeClass::Expanded,
		});
	}
}
