// Adapted from gpui 0.3.0, `src/elements/animation.rs`.

use std::fmt::{self, Debug, Formatter};
use std::rc::Rc;
use std::time::Duration;

pub use easing::*;

use crate::element::{ElementKind, seal};
use crate::window::DrawnFrame;
use crate::{AnyElement, Element, ElementId, IntoElement, ParentElement};

/// An animation that can be applied to an element.
#[derive(Clone)]
pub struct Animation {
	/// The amount of time for which this animation should run.
	pub duration: Duration,
	/// Whether to repeat this animation when it finishes.
	pub oneshot: bool,
	/// Whether to derive the phase from a shared clock. See [`Animation::repeat_synced`].
	pub synced: bool,
	/// A function that maps normalized time to an animated value.
	/// The result may exceed 0..1 for easing functions that overshoot.
	pub easing: Rc<dyn Fn(f32) -> f32>,
}

impl Animation {
	/// Create a new animation with the given duration.
	/// By default the animation will only run once and will use a linear easing function.
	#[must_use]
	pub fn new(duration: Duration) -> Self {
		Self {
			duration,
			oneshot: true,
			synced: false,
			easing: Rc::new(linear),
		}
	}

	/// Set the animation to loop when it finishes.
	/// An animation of no duration does not loop: it stands at its end.
	#[must_use]
	pub fn repeat(mut self) -> Self {
		self.oneshot = false;
		self
	}

	/// Set the animation to loop when it finishes, phase-locked to a clock shared by the whole
	/// window.
	#[must_use]
	pub fn repeat_synced(mut self) -> Self {
		self.oneshot = false;
		self.synced = true;
		self
	}

	/// Sets the easing function used to map normalized time to an animated value.
	///
	/// The output is not clamped, allowing physical easing functions such as
	/// springs to overshoot.
	#[must_use]
	pub fn with_easing(mut self, easing: impl Fn(f32) -> f32 + 'static) -> Self {
		self.easing = Rc::new(easing);
		self
	}
}

impl Debug for Animation {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Animation")
			.field("duration", &self.duration)
			.field("oneshot", &self.oneshot)
			.field("synced", &self.synced)
			.finish_non_exhaustive()
	}
}

/// An extension trait for adding the animation wrapper to both Elements and Components.
pub trait AnimationExt {
	/// Render this component or element with an animation.
	///
	/// The view that renders it is rendered again for each frame the host draws until the
	/// animation ends, and the time that has passed is the time of that frame divided by the
	/// animator duration scale, so each frame waits for the app's thread. The animation starts at
	/// the first frame the host draws after the render that shows it. While the scale is 0 it
	/// stands at its end and asks for no frames. See
	/// [`WindowExt::animator_duration_scale`](crate::android::WindowExt::animator_duration_scale).
	fn with_animation(
		self, id: impl Into<ElementId>, animation: Animation,
		animator: impl Fn(Self, f32) -> Self + 'static,
	) -> AnimationElement<Self>
	where
		Self: Sized,
	{
		AnimationElement {
			id: id.into(),
			element: self,
			animator: Box::new(move |this, _, value| animator(this, value)),
			animations: vec![animation],
		}
	}

	/// Render this component or element with a chain of animations.
	///
	/// Its frames are timed as those of [`with_animation`](Self::with_animation) are, and each
	/// animation of the chain starts at the frame that the one before ended at.
	///
	/// # Panics
	///
	/// Panics when it is rendered if `animations` is empty.
	fn with_animations(
		self, id: impl Into<ElementId>, animations: Vec<Animation>,
		animator: impl Fn(Self, usize, f32) -> Self + 'static,
	) -> AnimationElement<Self>
	where
		Self: Sized,
	{
		AnimationElement {
			id: id.into(),
			element: self,
			animator: Box::new(animator),
			animations,
		}
	}
}

impl<E: IntoElement + 'static> AnimationExt for E {}

/// A GPUI element that applies an animation to another element.
pub struct AnimationElement<E> {
	id: ElementId,
	element: E,
	animations: Vec<Animation>,
	animator: Box<dyn Fn(E, usize, f32) -> E + 'static>,
}

impl<E> AnimationElement<E> {
	/// Returns a new [`AnimationElement<E>`] after applying the given function
	/// to the element being animated.
	#[must_use]
	pub fn map_element(mut self, f: impl FnOnce(E) -> E) -> Self {
		self.element = f(self.element);
		self
	}
}

impl<E: ParentElement> ParentElement for AnimationElement<E> {
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
		self.element.extend(elements);
	}
}

impl<E: Debug> Debug for AnimationElement<E> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("AnimationElement")
			.field("id", &self.id)
			.field("element", &self.element)
			.field("animations", &self.animations)
			.finish_non_exhaustive()
	}
}

impl<E: IntoElement + 'static> seal::Sealed for AnimationElement<E> {}

impl<E: IntoElement + 'static> Element for AnimationElement<E> {
	fn into_any(self) -> AnyElement {
		let Self {
			id,
			element,
			animations,
			animator,
		} = self;
		AnyElement(ElementKind::Animation(RenderAnimation {
			id,
			animations,
			render: Box::new(move |index, delta| {
				animator(element, index, delta).into_any_element()
			}),
		}))
	}
}

/// An [`AnimationElement`] that the tree renders as it reaches it, with the state it keeps for
/// the element's place.
pub(crate) struct RenderAnimation {
	pub(crate) id: ElementId,
	animations: Vec<Animation>,
	render: Box<dyn FnOnce(usize, f32) -> AnyElement>,
}

/// Which of an element's animations runs, and where it is in its run.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AnimationState {
	run: Run,
	animation_ix: usize,
}

/// Where an element's running animation is.
#[derive(Debug, Clone, Copy, Default)]
enum Run {
	/// It starts at the next new frame, and shows its start until then.
	#[default]
	Waiting,
	/// It started at this time of the window's animation clock.
	Since(Duration),
	/// It stands at the end of the last of its animations, or of one of no duration that repeats,
	/// where a scale of 0 put it.
	Ended,
}

impl RenderAnimation {
	/// Renders the element as `state` and `frame` have it, and moves `state` on. Returns the
	/// element, and whether the animation stands still from now on: it ended, with the last of its
	/// animations at its end, or it repeats an animation of no duration, which stands at the end of
	/// its first run.
	///
	/// An animation that has not started starts at `frame` if `frame` is new, and is rendered at
	/// its start until then, or in the phase of the clock if it is synced. While `scale`, the
	/// animator duration scale, is 0, it stands still at once.
	///
	/// # Panics
	///
	/// Panics if the element has no animations.
	pub(crate) fn render(
		self, state: &mut AnimationState, frame: Option<DrawnFrame>, scale: f32,
	) -> (AnyElement, bool) {
		assert!(
			!self.animations.is_empty(),
			"`with_animations` is given at least one animation"
		);
		if scale == 0. {
			return self.stand(state);
		}
		let last = self.animations.len() - 1;
		// The chain can be shorter than on the render that handed off to this index.
		state.animation_ix = state.animation_ix.min(last);
		let animation_ix = state.animation_ix;
		let animation = &self.animations[animation_ix];
		if let (Run::Waiting, Some(frame)) = (state.run, frame.filter(|frame| frame.new)) {
			state.run = Run::Since(frame.time);
		}
		let mut delta = 0.;
		let mut done = false;
		match (state.run, frame) {
			(Run::Ended, _) => {
				delta = 1.0;
				done = true;
			}
			(Run::Waiting | Run::Since(_), Some(frame))
				if animation.synced && !animation.duration.is_zero() =>
			{
				// Reduce modulo the duration before f32 conversion, which loses sub-second
				// precision at scale.
				let phase = frame.time.as_nanos() % animation.duration.as_nanos();
				delta = Duration::from_nanos_u128(phase).as_secs_f32()
					/ animation.duration.as_secs_f32();
			}
			(Run::Since(start), Some(frame)) => {
				// The animation clock never goes back.
				let elapsed = frame.time.saturating_sub(start);
				// Upstream's time since the start is never zero, so there an animation of no
				// duration is past its end when it is first rendered.
				delta = if animation.duration.is_zero() {
					f32::INFINITY
				} else {
					elapsed.as_secs_f32() / animation.duration.as_secs_f32()
				};
				if delta > 1.0 {
					if animation.oneshot {
						if animation_ix >= last {
							done = true;
						} else {
							state.run = Run::Since(frame.time);
							state.animation_ix += 1;
						}
						delta = 1.0;
					} else if animation.duration.is_zero() {
						done = true;
						delta = 1.0;
					} else {
						delta %= 1.0;
					}
				}
			}
			(Run::Waiting | Run::Since(_), _) => {}
		}
		let delta = (animation.easing)(delta);
		((self.render)(animation_ix, delta), done)
	}

	/// Renders the element standing still while animations are off: at the end of the last of its
	/// animations, or of the run of the one that repeats, which starts its next run at the next
	/// new frame once they are on unless it has no duration.
	fn stand(self, state: &mut AnimationState) -> (AnyElement, bool) {
		let last = self.animations.len() - 1;
		state.animation_ix = state.animation_ix.min(last);
		while state.animation_ix < last && self.animations[state.animation_ix].oneshot {
			state.animation_ix += 1;
		}
		let animation = &self.animations[state.animation_ix];
		state.run = if animation.oneshot || animation.duration.is_zero() {
			Run::Ended
		} else {
			Run::Waiting
		};
		(
			(self.render)(state.animation_ix, (animation.easing)(1.0)),
			true,
		)
	}
}

impl Debug for RenderAnimation {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RenderAnimation")
			.field("id", &self.id)
			.field("animations", &self.animations)
			.finish_non_exhaustive()
	}
}

mod easing {
	use std::f32::consts::PI;

	/// The linear easing function, or delta itself.
	#[must_use]
	pub fn linear(delta: f32) -> f32 {
		delta
	}

	/// The quadratic easing function, delta * delta.
	#[must_use]
	pub fn quadratic(delta: f32) -> f32 {
		delta * delta
	}

	/// The quadratic ease-in-out function, which starts and ends slowly but speeds up in the middle.
	#[must_use]
	pub fn ease_in_out(delta: f32) -> f32 {
		if delta < 0.5 {
			2.0 * delta * delta
		} else {
			let x = -2.0 * delta + 2.0;
			1.0 - x * x / 2.0
		}
	}

	/// The Quint ease-out function, which starts quickly and decelerates to a stop.
	pub fn ease_out_quint() -> impl Fn(f32) -> f32 {
		move |delta| 1.0 - (1.0 - delta).powi(5)
	}

	/// Apply the given easing function, first in the forward direction and then in the reverse direction.
	pub fn bounce(easing: impl Fn(f32) -> f32) -> impl Fn(f32) -> f32 {
		move |delta| {
			if delta < 0.5 {
				easing(delta * 2.0)
			} else {
				easing((1.0 - delta) * 2.0)
			}
		}
	}

	/// A heartbeat: a strong beat, a weaker one, then a rest. Starts and ends at 0 and peaks at 1.
	#[must_use]
	pub fn heartbeat(delta: f32) -> f32 {
		let beat = |center: f32, width: f32, height: f32| {
			let x = (delta - center) / width;
			height * (-x * x).exp()
		};
		beat(0.2, 0.06, 1.0) + beat(0.4, 0.05, 0.58)
	}

	/// A custom easing function for pulsating alpha that slows down as it approaches 0.1.
	pub fn pulsating_between(min: f32, max: f32) -> impl Fn(f32) -> f32 {
		let range = max - min;

		move |delta| {
			let t = (delta * 2.0 * PI).sin();
			let breath = f32::midpoint(t * t * t, t);
			let normalized_alpha = f32::midpoint(breath, 1.0);

			min + (normalized_alpha * range)
		}
	}
}
