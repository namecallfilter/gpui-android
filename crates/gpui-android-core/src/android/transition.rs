use std::time::Duration;

use gpui_android_wire::{self as wire, PropId, TimingKind};

use crate::{InteractiveElement, StyleRefinement};

/// What a transition moves: one of an element's props, or a few that change together.
///
/// A prop that goes back to the value it has with no style of its own, as when its style is
/// removed, moves there like to any other value. A change of a length between dp and a fraction
/// applies at once, unless it is drawn at 0 or goes to 0, which is a length in either.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Animated {
	/// The element's opacity, which stays between 0 and 1 while a spring overshoots.
	Opacity,
	/// How far the element is drawn from where it is laid out, along both axes, where a fraction is
	/// of the element's size.
	Translate,
	/// How many times its size the element is drawn, along both axes.
	Scale,
	/// How far the element is turned.
	Rotation,
	/// The element's background color. A gradient changes at once.
	Background,
	/// The color of the element's border.
	BorderColor,
	/// The color that the element's text style gives: that of the texts and text inputs in the
	/// element that take their color from it, and an svg's own. A text or input in an element
	/// that gives a text color, a transition of it or a binding of it moves only as that element's
	/// transition or binding says, and changes at once with neither. A run of styled text in a
	/// color of its own changes at once.
	TextColor,
	/// The radius of each of the element's corners, which never goes below 0 while a spring
	/// overshoots.
	CornerRadii,
	/// How far above its parent the element is, which never goes below 0 while a spring
	/// overshoots.
	Elevation,
	/// How blurred the element is, which never goes below 0 while a spring overshoots.
	Blur,
	/// The width of the element's border along each edge, which never goes below 0 while a spring
	/// overshoots. A border that takes room in layout, which is not an
	/// [overlay](super::StyledExt::border_overlay), moves what is in the element on its way, as a
	/// padding does.
	BorderWidths,
	/// Where the [gap](super::StyledExt::border_gap) in the element's border starts and how long
	/// it is, which never go below 0 while a spring overshoots.
	#[deprecated(
		note = "move a hole that `BlendMode::DestinationOut` cuts in a `layer` with `Animated::Size` or `Animated::Translate`"
	)]
	BorderGap,
	/// The element's width and height, which never go below 0 while a spring overshoots. What is
	/// laid out around the element moves with it. A change from `auto` to a length in pixels or
	/// rems, or to 0, moves from the size the element was laid out at, and a change from one of
	/// those to `auto` moves to the size that `auto` gives it, after which the size follows what is
	/// in the element again, as an accordion opens and closes. A change between `auto` and a
	/// fraction applies at once.
	Size,
	/// The element's padding along each edge, which never goes below 0 while a spring overshoots.
	Padding,
	/// The element's margin along each edge, which can go below 0 while a spring overshoots.
	Margin,
	/// The gaps between the element's children, along both axes, which never go below 0 while a
	/// spring overshoots.
	Gap,
	/// A canvas's drawing, and what a [`DrawnElement`](super::DrawnElement) draws. A render that
	/// draws it again moves each number and color of the old drawing to the new one's, when the two
	/// match: when they have the same commands in the same order with the same structure, the same
	/// path verbs, fill or stroke, cap, join, number of dashes, kind of paint and nesting of clips and
	/// transforms. A drawing that does not match
	/// the one shown, or that was drawn at another size, applies at once. Where a spring
	/// overshoots, a color's channels stay from 0 to 1, a stroke's width and miter limit, a
	/// dash, a clip's size and a quad's size, radii and border widths stay at 0 or more, and the
	/// other numbers go past their ends. A stroke held at no width is not drawn, and a line whose
	/// dashes and gaps are all held at 0 is drawn solid, as one painted with dashes of no length is.
	/// Any other element has no drawing for it to move.
	Drawing,
}

impl Animated {
	/// The wire props that this moves.
	pub(crate) fn props(self) -> &'static [PropId] {
		match self {
			Self::Opacity => &[PropId::Opacity],
			Self::Translate => &[PropId::TranslateX, PropId::TranslateY],
			Self::Scale => &[PropId::ScaleX, PropId::ScaleY],
			Self::Rotation => &[PropId::Rotation],
			Self::Background => &[PropId::Background],
			Self::BorderColor => &[PropId::BorderColor],
			Self::TextColor => &[PropId::TextColor],
			Self::CornerRadii => &[
				PropId::TopLeftRadius,
				PropId::TopRightRadius,
				PropId::BottomRightRadius,
				PropId::BottomLeftRadius,
			],
			Self::Elevation => &[PropId::Elevation],
			Self::Blur => &[PropId::Blur],
			Self::BorderWidths => &[
				PropId::BorderTopWidth,
				PropId::BorderRightWidth,
				PropId::BorderBottomWidth,
				PropId::BorderLeftWidth,
			],
			#[expect(deprecated, reason = "a gap moves until it is removed")]
			Self::BorderGap => &[PropId::BorderGapStart, PropId::BorderGapLength],
			Self::Size => &[PropId::Width, PropId::Height],
			Self::Padding => &[
				PropId::PaddingTop,
				PropId::PaddingRight,
				PropId::PaddingBottom,
				PropId::PaddingLeft,
			],
			Self::Margin => &[
				PropId::MarginTop,
				PropId::MarginRight,
				PropId::MarginBottom,
				PropId::MarginLeft,
			],
			Self::Gap => &[PropId::ColumnGap, PropId::RowGap],
			Self::Drawing => &[PropId::DisplayList, PropId::ContentDrawing],
		}
	}
}

/// An easing curve, as CSS's `cubic-bezier()` gives one: a cubic Bézier curve from (0, 0) to
/// (1, 1) through two control points, of the part of a change made by each part of its duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
	x1: f32,
	y1: f32,
	x2: f32,
	y2: f32,
}

impl CubicBezier {
	/// CSS's `ease`: quick at first, then slowing down.
	pub const EASE: Self = Self::new(0.25, 0.1, 0.25, 1.);
	/// Starting slowly.
	pub const EASE_IN: Self = Self::new(0.42, 0., 1., 1.);
	/// Starting and ending slowly.
	pub const EASE_IN_OUT: Self = Self::new(0.42, 0., 0.58, 1.);
	/// Ending slowly.
	pub const EASE_OUT: Self = Self::new(0., 0., 0.58, 1.);
	/// The same speed throughout.
	pub const LINEAR: Self = Self::new(0., 0., 1., 1.);

	/// The curve through the control points (`x1`, `y1`) and (`x2`, `y2`). A y outside 0 to 1
	/// overshoots.
	///
	/// # Panics
	///
	/// Panics if an x is not from 0 to 1, or if a y is not a finite number.
	#[must_use]
	pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
		assert!(
			x1 >= 0. && x1 <= 1. && x2 >= 0. && x2 <= 1.,
			"each x of an easing curve is from 0 to 1"
		);
		assert!(
			y1.is_finite() && y2.is_finite(),
			"each y of an easing curve is a finite number"
		);
		Self { x1, y1, x2, y2 }
	}

	/// This curve as the wire has it.
	pub(crate) fn to_easing(self) -> wire::Easing {
		let Self { x1, y1, x2, y2 } = self;
		wire::Easing { x1, y1, x2, y2 }
	}
}

/// How a transition moves a prop to a new value, or an animation a driven value to its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
	of: TimingOf,
	delay: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TimingOf {
	Tween {
		duration: Duration,
		easing: CubicBezier,
	},
	Spring {
		stiffness: f32,
		damping_ratio: f32,
	},
}

impl Timing {
	/// Over `duration`, along `easing`.
	#[must_use]
	pub fn tween(duration: Duration, easing: CubicBezier) -> Self {
		Self::of(TimingOf::Tween { duration, easing })
	}

	/// As a spring pulls a prop or value that weighs 1: one of `stiffness`, damped by
	/// `damping_ratio`, a part of the damping that brings it to rest soonest without overshooting.
	/// A spring with a ratio below 1 overshoots its target.
	///
	/// # Panics
	///
	/// Panics unless `stiffness` and `damping_ratio` are finite numbers above 0.
	#[must_use]
	pub fn spring(stiffness: f32, damping_ratio: f32) -> Self {
		assert!(
			stiffness > 0. && stiffness.is_finite(),
			"a spring's stiffness is a finite number above 0"
		);
		assert!(
			damping_ratio > 0. && damping_ratio.is_finite(),
			"a spring's damping ratio is a finite number above 0"
		);
		Self::of(TimingOf::Spring {
			stiffness,
			damping_ratio,
		})
	}

	/// This timing after `delay`, in place of any it had: what it moves holds where it is, at rest,
	/// until the delay has passed, and then moves from rest. Android's animator duration scale
	/// scales the delay as it does the rest.
	#[must_use]
	pub fn delayed(self, delay: Duration) -> Self {
		Self { delay, ..self }
	}

	const fn of(of: TimingOf) -> Self {
		Self {
			of,
			delay: Duration::ZERO,
		}
	}

	/// This timing as the wire has it.
	pub(crate) fn to_wire(self) -> wire::Timing {
		let delay = self.delay.as_secs_f32() * 1000.;
		match self.of {
			TimingOf::Tween { duration, easing } => wire::Timing {
				kind: TimingKind::Tween,
				duration: duration.as_secs_f32() * 1000.,
				x1: easing.x1,
				y1: easing.y1,
				x2: easing.x2,
				y2: easing.y2,
				stiffness: 0.,
				damping_ratio: 0.,
				delay,
			},
			TimingOf::Spring {
				stiffness,
				damping_ratio,
			} => wire::Timing {
				kind: TimingKind::Spring,
				duration: 0.,
				x1: 0.,
				y1: 0.,
				x2: 0.,
				y2: 0.,
				stiffness,
				damping_ratio,
				delay,
			},
		}
	}
}

/// What this engine adds to [`InteractiveElement`], a [`Canvas`](crate::Canvas) among them:
/// transitions, which the host runs on its own frames, so they keep moving while the app is busy.
///
/// A transition moves a prop to each new value that a later render gives it, from where the prop
/// is then. One that arrives while the prop is still moving starts from where it has got to, and a
/// spring keeps its speed. A transition takes as long as its timing says times Android's animator
/// duration scale, and while the scale is 0, as when Android's settings turn animations off, every
/// change applies at once. The app only ever sees the values it gave.
pub trait TransitionElement: InteractiveElement + Sized {
	/// Have the host move `animated` to each new value with `timing`. A later transition of the
	/// same prop replaces this one.
	///
	/// The values the element is created with apply at once. A change in the same render as a
	/// change of the element's transitions is moved by the transitions it had before.
	#[must_use]
	fn transition(mut self, animated: Animated, timing: Timing) -> Self {
		self.interactivity()
			.extras_mut()
			.transitions
			.push((animated, timing));
		self
	}

	/// Have the element, when a render adds it to what the app shows, start from the style that
	/// `f` gives it and move to its own as its transitions move it: its entrance. Only the props
	/// that are drawn and not laid out take part: opacity, the transforms, the background and
	/// border colors, the corner radii, elevation, blur, and the start and length of the border's
	/// gap. One that has no transition starts at its own value, and so does a translation that the
	/// entrance gives in another unit than its own, unless one of the two is 0.
	///
	/// An element has no entrance when it is shown in the window's first render, or again in a new
	/// Activity, or in a list's row that the list had no node for, as one that comes into sight.
	#[must_use]
	fn entrance(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().entrance_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}

	/// Have the element, when a render removes it from what the app shows, go to the style that
	/// `f` gives it as its transitions move it: its exit. The host keeps drawing it where it was
	/// until it gets there, though it is gone from the app at once: it takes no input, and the
	/// element that takes its place, whatever its id, is shown at once. The same props take part
	/// as in an [entrance](Self::entrance), by the same rules, and one that has no transition goes
	/// to the exit's value at once. An exit that moves nothing ends at once.
	///
	/// When a render removes an element together with what it holds, only the exit of the
	/// outermost runs, and the overlays declared in them go at once. A native view has no exit,
	/// and the view it holds goes at once from inside an element that exits. The host draws an
	/// element that exits over those that its parent still shows, and an overlay over the other
	/// overlays. An exit ends early when the element it is drawn in goes, moves among its siblings
	/// or leaves a list's sight.
	#[must_use]
	fn exit(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
		self.interactivity().extras_mut().exit_style =
			Some(Box::new(f(StyleRefinement::default())));
		self
	}
}

impl<E: InteractiveElement> TransitionElement for E {}
