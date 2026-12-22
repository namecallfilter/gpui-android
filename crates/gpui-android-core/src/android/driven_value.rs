//! Numbers that live on the host and move props without a render, which GPUI has no need of on a
//! desktop, where the app thread draws every frame.

use std::ops::RangeInclusive;
use std::time::Duration;
use std::{iter, mem};

use futures_channel::oneshot;
use gpui_android_wire::{
	self as wire, Binding, MappingBuf, PropChange, Repeat, StopsBuf, ValueId, ValueIdsBuf,
	ValueSource,
};
use serde::{Deserialize, Serialize};

use super::{Animated, Drag, DragEnded, DragStarted, FrameLength, Pinch, Timing};
use crate::node_props::{DEFAULT_REM_SIZE, definite_length, finite_scale, opacity, rgba};
use crate::{
	AbsoluteLength, App, Axis, Context, DefiniteLength, Entity, Hsla, InteractiveElement,
	ListState, Pixels, ScrollHandle, StyleRefinement, Task,
};

/// A number that lives on the host, and moves the props of elements bound to it on the frame it
/// changes, whether or not the app thread is free. One value can move props of several elements,
/// such as a panel's translation and the opacity of the scrim behind it.
///
/// The app makes one with `cx.new(|cx| DrivenValue::free(0., cx))`, or a value the host runs
/// itself with [`looping`](Self::looping), or that an element's scrolls move with
/// [`scroll_offset`](Self::scroll_offset), [`scroll_movement`](Self::scroll_movement),
/// [`list_offset`](Self::list_offset) or [`list_movement`](Self::list_movement), or that presses
/// move with [`pressed`](Self::pressed), or that the system's back gesture moves with
/// [`back`](Self::back), and keeps the entity as it
/// keeps a [`ScrollHandle`]. The host has the value from the first batch that binds a prop to it,
/// or that shows an element whose scrolls move it, that presses it or whose back gesture moves it,
/// until a batch after its last handle is dropped. An element holds a handle to each value it
/// binds, presses or its back gesture moves, and a scroll handle or list state to each value its
/// scrolls move, so no element outlives a value it uses.
///
/// [`number`](Self::number) is the last number the app was told or set. The host tells the app of
/// its own changes to the number only while the app observes the value: while it has an
/// [`observe`](Context::observe) of it, or while a view that the window shows read it, with
/// [`read`](Entity::read) or [`read_with`](Entity::read_with), in its last render. A render that
/// only sets or animates the value does not observe it.
#[derive(Debug)]
pub struct DrivenValue {
	id: ValueId,
	source: ValueSource,
	number: f32,
	/// How many times the app has set or animated the number. An animation's token is how many
	/// there were with it.
	commands: u32,
	/// The app's last command, if it is an animation that has not settled.
	animation: Option<Animation>,
	/// The task of each animation that has not settled, by token.
	tasks: Vec<(u32, oneshot::Sender<Settled>)>,
	/// Whether the host told of a drag of the value that it has not told the end of.
	dragging: bool,
}

/// The range that the scrolls of a [`scroll_movement`](DrivenValue::scroll_movement) or a
/// [`list_movement`](DrivenValue::list_movement) keep it in: a range of numbers, or from 0 to a
/// [`FrameLength`], as `0.0..=56.0` or `header.height()` makes one.
#[derive(Debug, Clone, PartialEq)]
pub struct MovementRange(Range);

#[derive(Debug, Clone, PartialEq)]
enum Range {
	Numbers(RangeInclusive<f32>),
	ToFrame(FrameLength),
}

impl From<RangeInclusive<f32>> for MovementRange {
	fn from(range: RangeInclusive<f32>) -> Self {
		Self(Range::Numbers(range))
	}
}

impl From<FrameLength> for MovementRange {
	fn from(length: FrameLength) -> Self {
		Self(Range::ToFrame(length))
	}
}

/// An animation of a value to `target` with `timing`.
#[derive(Debug, Clone, Copy)]
struct Animation {
	target: f32,
	timing: wire::Timing,
	/// Whether a host has been given the animation.
	sent: bool,
}

/// What a host is to be given of the app's last command of a value.
pub(crate) enum Command {
	/// The number the app set.
	Set(f32),
	Animate {
		token: u32,
		target: f32,
		timing: wire::Timing,
	},
}

/// How an animation of a driven value ended, with the value's number then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Settled {
	/// The value reached the animation's target.
	Completed(f32),
	/// Something else moved the value first, or the app dropped the value.
	Interrupted(f32),
}

impl Settled {
	/// The value's number when the animation ended.
	#[must_use]
	pub fn number(self) -> f32 {
		match self {
			Self::Completed(number) | Self::Interrupted(number) => number,
		}
	}
}

impl DrivenValue {
	/// A value at `number` that only the app moves.
	///
	/// # Panics
	///
	/// Panics if `number` is not a finite number.
	pub fn free(number: f32, cx: &mut Context<Self>) -> Self {
		assert!(number.is_finite(), "a driven value is a finite number");
		Self::new(cx.value_ids.next(), ValueSource::Free, number)
	}

	/// A value that the host runs from 0 to 1 over `period`, and on as `repeat` says, on every
	/// frame while a node bound to it is shown and the Activity is started, whether or not the app
	/// thread is free. Each period takes `period` times Android's animator duration scale, and
	/// while the scale is 0 the value stands at 1. It starts at 0, or at 1 while the scale is 0,
	/// and starts so again each time the app attaches a host.
	///
	/// # Panics
	///
	/// Panics if `period` is zero.
	pub fn looping(period: Duration, repeat: Repeat, cx: &mut Context<Self>) -> Self {
		assert!(!period.is_zero(), "a looping value takes some time to loop");
		let source = ValueSource::Looping {
			period: period.as_secs_f32() * 1000.,
			repeat,
		};
		Self::new(cx.value_ids.next(), source, 0.)
	}

	/// A value that the host keeps at how far the element that tracks `handle` is scrolled along
	/// `axis`, in logical pixels, on every frame it scrolls, whether or not the app thread is
	/// free. It grows as the element's content moves up or left, so it is the handle's
	/// [`offset`](ScrollHandle::offset) negated, which it starts at.
	///
	/// The handle holds the value until the handle is dropped. The scrolls of an element that
	/// tracks the handle move it, and it stands still while no element that scrolls tracks the
	/// handle.
	pub fn scroll_offset(handle: &ScrollHandle, axis: Axis, cx: &mut Context<Self>) -> Self {
		use crate::Along;

		let id = cx.value_ids.next();
		handle.link(cx.entity(), id);
		let source = ValueSource::ScrollOffset {
			axis: wire_axis(axis),
		};
		Self::new(id, source, 0. - f32::from(handle.offset().along(axis)))
	}

	/// A value that the host moves by each distance, in logical pixels, that the element that
	/// tracks `handle` scrolls along `axis`, whether or not the app thread is free: up as the
	/// element's content moves up or left, and down as it moves back, kept in `range`. It starts
	/// at the start of `range`, which can follow a frame as a
	/// [`list_movement`](Self::list_movement)'s does.
	///
	/// The user's scrolls move it, as do those that accessibility services make and those that
	/// bring a focused view into sight. A jump to where the handle asks does not, nor a scroll
	/// that a change in the size of the element's content makes, but each leaves the value no
	/// further above the start of `range` than the element is then scrolled from its start. So a
	/// bar that slides out as the value grows is back at once when the app takes the element to
	/// its start, or leaves it too little content to scroll.
	///
	/// The handle holds the value until the handle is dropped. The scrolls of an element that
	/// tracks the handle move it, and it stands still while no element that scrolls tracks the
	/// handle.
	///
	/// # Panics
	///
	/// Panics if an end of `range` is not a finite number, or its start is after its end.
	pub fn scroll_movement(
		handle: &ScrollHandle, axis: Axis, range: impl Into<MovementRange>, cx: &mut Context<Self>,
	) -> Self {
		let id = cx.value_ids.next();
		handle.link(cx.entity(), id);
		Self::movement(id, axis, range.into())
	}

	/// A value that the host moves by each distance, in logical pixels, that a list that shows
	/// `list` scrolls, whether or not the app thread is free: up as the list's items move up, or
	/// toward its start if it is [horizontal](super::ListElement::horizontal), and down as they
	/// move back, kept in `range`. It starts at the start of `range`.
	///
	/// `range` is a range of numbers, or a [`FrameLength`], which keeps the value from 0 to that
	/// length, or from the length to 0 if it is below 0. The host takes the length from the frame
	/// as it takes one for a prop of the list, such as
	/// [`translate_y_frame`](super::FrameElement::translate_y_frame), in each layout that lays out
	/// both, before it draws them. So the value that slides a header out with `header.height()`
	/// goes as far as the header is tall, as its height changes, and a header that gets shorter
	/// than the value takes the value down with it. The value is kept at 0 until the host first
	/// lays the frame out, and keeps the last length it took while it follows no frame.
	///
	/// The user's scrolls move it, as do those that accessibility services make and those that
	/// bring a focused view into sight. A [`scroll_to`](ListState::scroll_to) of the state does
	/// not, nor items that come and go, as in a [`splice`](ListState::splice), but each leaves the
	/// value no further above the start of `range` than the list is then scrolled from its top, as
	/// [`list_offset`](Self::list_offset) has it. So a bar that slides out as the value grows is
	/// back at once when the app takes the list to its top, or leaves it too few items to scroll.
	///
	/// The state holds the value until the state is dropped. The scrolls of a list that shows the
	/// state move it, and it stands still while no list does.
	///
	/// # Panics
	///
	/// Panics if an end of `range` is not a finite number, or its start is after its end.
	pub fn list_movement(
		list: &ListState, range: impl Into<MovementRange>, cx: &mut Context<Self>,
	) -> Self {
		let id = cx.value_ids.next();
		list.link(cx.entity(), id);
		Self::movement(id, Axis::Vertical, range.into())
	}

	/// A value that the host keeps at how far, in logical pixels, the items of a list that shows
	/// `list` have scrolled up from where the first of them is at the list's top, or toward its
	/// start from where the first is at its start if it is
	/// [horizontal](super::ListElement::horizontal), on every frame the list scrolls or is laid
	/// out, whether or not the app thread is free.
	///
	/// The value is exact while the list has its first item in sight, and is [`f32::MAX`] while
	/// it has only later items in sight, as an app that observes it is told too. So it is for
	/// props bound through stops that end within the first item's height, not for arithmetic. A
	/// list whose first item is under its top, as a list aligned to its bottom has it while its
	/// items do not fill it, is at 0. Until the views of the first item come, the list shows a
	/// blank in its place, and the value is measured with the blank, whose height can be other
	/// than the item's.
	///
	/// It starts at 0, and the host moves it to where the list is as the list is first laid out,
	/// before the list is drawn. The list is given the views of the items it shows first with it,
	/// so the value is measured with them from the list's first frame.
	///
	/// The state holds the value until the state is dropped. The scrolls of a list that shows the
	/// state move it, and it stands still while no list does.
	pub fn list_offset(list: &ListState, cx: &mut Context<Self>) -> Self {
		let id = cx.value_ids.next();
		list.link(cx.entity(), id);
		let source = ValueSource::ScrollOffset {
			axis: wire::Axis::Vertical,
		};
		Self::new(id, source, 0.)
	}

	/// A value that the host moves to 1 with `press` while an element that
	/// [presses](DrivenElement::presses) it is pressed, a drag that [presses](Drag::presses) it
	/// holds a finger, or a list that [presses](super::ListElement::refresh_presses) it shows that
	/// it refreshes, and back to 0 with `release` once none does, whether or not the app thread is
	/// free. A press that comes before the value is back at 0, or a release before it gets to 1,
	/// moves it on from where it is, and a spring keeps its speed.
	/// Each move takes as long as its timing says times Android's animator duration scale, and
	/// while the scale is 0, as when Android's settings turn animations off, the value jumps. It
	/// starts at 0, and again at 0 each time the app attaches a host.
	pub fn pressed(press: Timing, release: Timing, cx: &mut Context<Self>) -> Self {
		let source = ValueSource::Pressed {
			press: press.to_wire(),
			release: release.to_wire(),
		};
		Self::new(cx.value_ids.next(), source, 0.)
	}

	/// A value that the host has at how far a list that it is the
	/// [refresh pull](super::ListElement::refresh_pull) of is pulled to refresh, whether or not the
	/// app thread is free: 0 at rest, 1 at the pull that refreshes the list once it is let go, and
	/// up to the list's [limit](super::ListElement::refresh_limit) past it. It moves to 1 while the
	/// list shows that it refreshes, and back to 0 as the list stops showing it, as the list
	/// [settles](super::ListElement::refresh_settle) it. It starts at 0, and again at 0 each time
	/// the app attaches a host.
	pub fn refresh_pull(cx: &mut Context<Self>) -> Self {
		Self::new(cx.value_ids.next(), ValueSource::RefreshPull, 0.)
	}

	/// A value at 0 that the system's predictive back gesture moves, from Android 14 on, while back
	/// goes to an element that [names it](super::BackHandlingElement::back_value), whether or not
	/// the app thread is free. A gesture moves it only if it starts with the value at 0: toward 1
	/// as it comes from the left edge of the screen, and toward -1 from the right. Once the gesture
	/// completes, the host settles the value at 1 or -1 with `settle`, and then the element's back
	/// listeners run, told that it [settled](super::BackEvent::settled) the value, whose
	/// [number](Self::number) is then 1 or -1 whether or not the app observes it, unless the host
	/// had yet to apply a command the app gave the value. Once the gesture is cancelled, the host
	/// settles the value at 0, and no listener runs. The value stays where a completed gesture
	/// settles it, so the app removes the element or sets the value to 0 again.
	///
	/// A gesture that starts with the value elsewhere, the back button, and back on a version of
	/// Android without the gesture run the listeners at once, told that nothing settled the value,
	/// and leave the value where it is.
	///
	/// The app sets and animates the value as it does a [free](Self::free) one, so that a button
	/// can play the motion of a completed gesture. A command that reaches the host during a gesture,
	/// or before the value has settled after it, takes the value over, and no listener runs for that
	/// gesture. A gesture whose element is removed or hidden before the value settles is cancelled.
	pub fn back(settle: Timing, cx: &mut Context<Self>) -> Self {
		let source = ValueSource::Back {
			settle: settle.to_wire(),
		};
		Self::new(cx.value_ids.next(), source, 0.)
	}

	fn new(id: ValueId, source: ValueSource, number: f32) -> Self {
		Self {
			id,
			source,
			number,
			commands: 0,
			animation: None,
			tasks: Vec::new(),
			dragging: false,
		}
	}

	fn movement(id: ValueId, axis: Axis, range: MovementRange) -> Self {
		let axis = wire_axis(axis);
		match range.0 {
			Range::Numbers(range) => {
				let (&min, &max) = (range.start(), range.end());
				assert!(
					min.is_finite() && max.is_finite() && min <= max,
					"a scroll moves a value in a range of finite numbers, from the lower to the \
					 higher, not {min}..={max}"
				);
				Self::new(id, ValueSource::ScrollMovement { axis, min, max }, min)
			}
			Range::ToFrame(length) => Self::new(id, length.scroll_movement(axis), 0.),
		}
	}

	/// The number as the app last set it or was told of it.
	#[must_use]
	pub fn number(&self) -> f32 {
		self.number
	}

	/// Whether a finger moves the value with a [`Drag`] or a [`Pinch`]: from the [`DragStarted`]
	/// that the value emits until the [`DragEnded`] that follows it, once the finger has lifted
	/// and the value come to rest, or until the host detaches. A change to it notifies the views
	/// that read the value and the value's observers, as a change to its number does.
	#[must_use]
	pub fn is_dragging(&self) -> bool {
		self.dragging
	}

	/// Sets the number. The value has it at once, and the host at the end of the turn, which moves
	/// each prop bound to it then. This is a command, as [`animate_to`](Self::animate_to) is, and
	/// stops the animation the app asked for before.
	///
	/// # Panics
	///
	/// Panics if `number` is not a finite number, or if the value is neither [`free`](Self::free)
	/// nor [back-linked](Self::back), since the host alone moves any other.
	#[track_caller]
	pub fn set(&mut self, number: f32, cx: &mut Context<Self>) {
		self.command(number);
		self.number = number;
		cx.notify();
	}

	/// Has the host move the number to `target` with `timing`, on every frame until it gets there,
	/// whether or not the app thread is free. It moves from where the value is on the host, and a
	/// spring that takes over from another animation keeps its speed. It takes as long as `timing`
	/// says times Android's animator duration scale, and while the scale is 0, as when Android's
	/// settings turn animations off, the value jumps to `target`.
	///
	/// This is a command, as [`set`](Self::set) is, and the later of two commands takes over from
	/// the one before. The task resolves once:
	/// - as [`Settled::Completed`] at `target` once the value gets there, which is at once while
	///   animations are off, and when a host detaches while the value moves;
	/// - as [`Settled::Interrupted`] where the host stopped the value, once a later command reaches
	///   the host;
	/// - as [`Settled::Interrupted`] at [`number`](Self::number) once a later command is given
	///   while no host has this one, which then never moves the value, or once the app drops the
	///   value.
	///
	/// [`number`](Self::number) is `target` once the animation completes. While the value moves,
	/// it is the number the host last told of, which the host does while the app observes the
	/// value, once a frame. A host is given the animation with the value, and a host that detaches
	/// before it has the animation never had it, so an animation that no host has waits for the
	/// next.
	///
	/// # Panics
	///
	/// Panics if `target` is not a finite number, or if the value is neither [`free`](Self::free)
	/// nor [back-linked](Self::back), since the host alone moves any other.
	pub fn animate_to(
		&mut self, target: f32, timing: Timing, cx: &mut Context<Self>,
	) -> Task<Settled> {
		let token = self.command(target);
		self.animation = Some(Animation {
			target,
			timing: timing.to_wire(),
			sent: false,
		});
		let (sender, receiver) = oneshot::channel();
		self.tasks.push((token, sender));
		cx.foreground_executor().spawn(async move {
			receiver
				.await
				.expect("a value tells each of its animations how it settled before it is dropped")
		})
	}

	/// Counts a command of the app to move the value to `number`, and returns how many there have
	/// been. An animation that no host was given ends here, where the value is.
	fn command(&mut self, number: f32) -> u32 {
		assert!(number.is_finite(), "a driven value is a finite number");
		assert!(
			matches!(self.source, ValueSource::Free | ValueSource::Back { .. }),
			"only the host moves a value that is not free or back-linked"
		);
		if let Some(animation) = self.animation.take()
			&& !animation.sent
		{
			self.resolve(self.commands, Settled::Interrupted(self.number));
		}
		self.commands = self
			.commands
			.checked_add(1)
			.expect("an app gives a value fewer than 2^32 commands");
		self.commands
	}

	fn resolve(&mut self, token: u32, settled: Settled) {
		if let Some(index) = self.tasks.iter().position(|&(waiting, _)| waiting == token) {
			let (_, task) = self.tasks.swap_remove(index);
			// The app may have dropped the task, and then no one waits for it.
			let _ = task.send(settled);
		}
	}

	pub(crate) fn id(&self) -> ValueId {
		self.id
	}

	pub(crate) fn source(&self) -> ValueSource {
		self.source
	}

	/// How many times the app has set or animated the number, which a host that has been given
	/// fewer of those commands is given the last of.
	pub(crate) fn commands(&self) -> u32 {
		self.commands
	}

	/// The app's last command: the animation, if one is the last and has not settled, or else
	/// the number.
	pub(crate) fn last_command(&self) -> Command {
		match self.animation {
			Some(Animation { target, timing, .. }) => Command::Animate {
				token: self.commands,
				target,
				timing,
			},
			None => Command::Set(self.number),
		}
	}

	/// Records that a host was given the app's last command.
	pub(crate) fn sent(&mut self) {
		if let Some(animation) = &mut self.animation {
			animation.sent = true;
		}
	}

	/// Records that the host detached, having told how each animation it had ended, so it never
	/// had one it did not tell of. Such an animation is left for the next host if it is the app's
	/// last command, and the others end here, where the value is. A drag whose end the host did
	/// not tell of ends here too, cancelled where the value is.
	pub(crate) fn host_detached(&mut self, cx: &mut Context<Self>) {
		if self.dragging {
			self.drag_ended(DragEnded::Cancelled(self.number), cx);
		}
		let last = self.animation.as_mut().map(|animation| {
			animation.sent = false;
			self.commands
		});
		for (_, task) in self
			.tasks
			.extract_if(.., |&mut (token, _)| Some(token) != last)
		{
			let _ = task.send(Settled::Interrupted(self.number));
		}
	}

	/// Records that the host moved the value to `number`, which notifies the views that read the
	/// value if it had another number.
	pub(crate) fn told(&mut self, number: f32, cx: &mut Context<Self>) {
		#[expect(
			clippy::float_cmp,
			reason = "only a number that differs at all changes what a view that reads the value renders"
		)]
		let unchanged = self.number == number;
		if unchanged {
			return;
		}
		self.number = number;
		cx.notify();
	}

	/// Records that a finger took the value to move it, which the value emits as [`DragStarted`].
	pub(crate) fn drag_started(&mut self, cx: &mut Context<Self>) {
		if !mem::replace(&mut self.dragging, true) {
			cx.notify();
		}
		cx.emit(DragStarted);
	}

	/// Records that the drag that moved the value ended as `ended` says, which the value emits.
	pub(crate) fn drag_ended(&mut self, ended: DragEnded, cx: &mut Context<Self>) {
		if mem::replace(&mut self.dragging, false) {
			cx.notify();
		}
		cx.emit(ended);
	}

	/// Records that the animation `token` ended as `settled` says, which tells the value of its
	/// number if the animation is the app's last command.
	pub(crate) fn settled(&mut self, token: u32, settled: Settled, cx: &mut Context<Self>) {
		if token == self.commands && self.animation.take().is_some() {
			self.told(settled.number(), cx);
		}
		self.resolve(token, settled);
	}
}

impl Drop for DrivenValue {
	fn drop(&mut self) {
		for (_, task) in self.tasks.drain(..) {
			let _ = task.send(Settled::Interrupted(self.number));
		}
	}
}

pub(super) fn wire_axis(axis: Axis) -> wire::Axis {
	match axis {
		Axis::Horizontal => wire::Axis::Horizontal,
		Axis::Vertical => wire::Axis::Vertical,
	}
}

/// Driven values that a node names in a prop: those that the scrolls of an element move, as its
/// scroll handle or list state holds them, those that the element presses, or those that a list
/// moves as it is pulled to refresh or presses as it refreshes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NamedValues {
	values: Vec<Entity<DrivenValue>>,
	ids: ValueIdsBuf,
}

impl NamedValues {
	/// The values that an element, a drag or a list [presses](DrivenElement::presses).
	///
	/// # Panics
	///
	/// Panics if one of them is not [`pressed`](DrivenValue::pressed).
	pub(crate) fn pressed(values: Vec<Entity<DrivenValue>>, cx: &App) -> Self {
		let mut named = Self::default();
		for value in values {
			let pressed = cx.read_untracked(&value);
			assert!(
				matches!(pressed.source, ValueSource::Pressed { .. }),
				"an element, a drag or a list presses only a value that `DrivenValue::pressed` made"
			);
			let id = pressed.id;
			named.push(value, id);
		}
		named
	}

	/// The values that a list moves as it is pulled to refresh.
	///
	/// # Panics
	///
	/// Panics if one of them is not one that [`DrivenValue::refresh_pull`] made.
	pub(crate) fn refresh_pulled(values: Vec<Entity<DrivenValue>>, cx: &App) -> Self {
		let mut named = Self::default();
		for value in values {
			let pulled = cx.read_untracked(&value);
			assert!(
				matches!(pulled.source, ValueSource::RefreshPull),
				"a list moves as it is pulled to refresh only a value that \
				 `DrivenValue::refresh_pull` made"
			);
			let id = pulled.id;
			named.push(value, id);
		}
		named
	}

	/// The value that the back gesture of an element moves, if it names one.
	///
	/// # Panics
	///
	/// Panics if it is not [back-linked](DrivenValue::back).
	pub(crate) fn back(value: Option<Entity<DrivenValue>>, cx: &App) -> Self {
		let mut named = Self::default();
		if let Some(value) = value {
			let back = cx.read_untracked(&value);
			assert!(
				matches!(back.source, ValueSource::Back { .. }),
				"an element's back gesture moves only a value that `DrivenValue::back` made"
			);
			let id = back.id;
			named.push(value, id);
		}
		named
	}

	pub(crate) fn push(&mut self, value: Entity<DrivenValue>, id: ValueId) {
		self.values.push(value);
		self.ids.push(&id);
	}

	pub(crate) fn values(&self) -> &[Entity<DrivenValue>] {
		&self.values
	}

	pub(crate) fn ids(&self) -> wire::ValueIds<'_> {
		self.ids.as_records()
	}
}

/// The ids of an app's driven values. Each value takes the next, so no id names a second value.
#[derive(Debug, Default)]
pub(crate) struct ValueIds {
	next: u32,
}

impl ValueIds {
	fn next(&mut self) -> ValueId {
		let id = ValueId(self.next);
		self.next = self
			.next
			.checked_add(1)
			.expect("an app makes fewer than 2^32 driven values");
		id
	}
}

/// One prop of an element and how it follows a value: through stops, each a number of the value
/// and the prop's value there, linear between them and clamped outside them, or as visibility.
///
/// Each constructor that takes stops panics if there are none, or if a stop's number is not a
/// finite number above the one before, and one that takes lengths if they are in two units:
/// lengths and fractions. A length of 0 is in either.
///
/// A layout prop that a value drives is laid out again on each frame the value moves, with what
/// is laid out around the element.
#[derive(Debug, Clone, PartialEq)]
pub struct Bound {
	prop: BoundProp,
	/// The mapping where a rem is [`DEFAULT_REM_SIZE`].
	mapping: MappingBuf,
	/// The stops as they were given, if one of them is in rems.
	in_rems: Option<Vec<(f32, DefiniteLength)>>,
}

/// One edge of an element, along which [`Bound::padding`], [`Bound::margin`] and
/// [`Bound::border_width`] drive its padding, margin or border width.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Edge {
	#[default]
	Top,
	Right,
	Bottom,
	Left,
}

/// One corner of an element, whose radius [`Bound::corner_radius`] drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corner {
	TopLeft,
	TopRight,
	BottomRight,
	BottomLeft,
}

/// A prop that a value can drive.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BoundProp {
	Opacity,
	TranslateX,
	TranslateY,
	ScaleX,
	ScaleY,
	Rotate,
	Background,
	BorderColor,
	TextColor,
	CornerRadius(Corner),
	Width,
	Height,
	Padding(Edge),
	Margin(Edge),
	Gap(Axis),
	BorderWidth(Edge),
	BorderGapStart,
	BorderGapLength,
	Elevation,
	Blur,
	Hidden,
	/// A canvas's drawing, which no style gives.
	Drawing,
}

impl Bound {
	/// The element's opacity, which is kept from 0 to 1.
	#[must_use]
	pub fn opacity(stops: impl IntoIterator<Item = (f32, f32)>) -> Self {
		let stops = stops.into_iter();
		Self::stops(
			BoundProp::Opacity,
			stops.map(|(at, value)| (at, wire::Prop::Opacity(opacity(value)))),
		)
	}

	/// How far right of where it is laid out the element is drawn, as
	/// [`translate_x`](super::StyledExt::translate_x) gives it.
	#[must_use]
	pub fn translate_x(stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>) -> Self {
		Self::lengths(BoundProp::TranslateX, stops)
	}

	/// How far down from where it is laid out the element is drawn, as
	/// [`translate_y`](super::StyledExt::translate_y) gives it.
	#[must_use]
	pub fn translate_y(stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>) -> Self {
		Self::lengths(BoundProp::TranslateY, stops)
	}

	/// How many times its width the element is drawn.
	#[must_use]
	pub fn scale_x(stops: impl IntoIterator<Item = (f32, f32)>) -> Self {
		let stops = stops.into_iter();
		Self::stops(
			BoundProp::ScaleX,
			stops.map(|(at, scale)| (at, wire::Prop::ScaleX(finite_scale(scale)))),
		)
	}

	/// How many times its height the element is drawn.
	#[must_use]
	pub fn scale_y(stops: impl IntoIterator<Item = (f32, f32)>) -> Self {
		let stops = stops.into_iter();
		Self::stops(
			BoundProp::ScaleY,
			stops.map(|(at, scale)| (at, wire::Prop::ScaleY(finite_scale(scale)))),
		)
	}

	/// How far the element is turned, in degrees clockwise.
	#[must_use]
	pub fn rotate(stops: impl IntoIterator<Item = (f32, f32)>) -> Self {
		let stops = stops.into_iter();
		Self::stops(
			BoundProp::Rotate,
			stops.map(|(at, degrees)| (at, wire::Prop::Rotation(degrees))),
		)
	}

	/// The element's background color.
	#[must_use]
	pub fn background(stops: impl IntoIterator<Item = (f32, impl Into<Hsla>)>) -> Self {
		let stops = stops
			.into_iter()
			.map(|(at, color)| (at, wire::Prop::Background(rgba(color.into()))));
		Self::stops(BoundProp::Background, stops)
	}

	/// The color of the element's border.
	#[must_use]
	pub fn border_color(stops: impl IntoIterator<Item = (f32, impl Into<Hsla>)>) -> Self {
		let stops = stops
			.into_iter()
			.map(|(at, color)| (at, wire::Prop::BorderColor(rgba(color.into()))));
		Self::stops(BoundProp::BorderColor, stops)
	}

	/// The color that the element's text style gives, as [`text_color`](crate::Styled::text_color)
	/// gives it: that of the texts and text inputs in the element that take their color from it,
	/// and an svg's own.
	#[must_use]
	pub fn text_color(stops: impl IntoIterator<Item = (f32, impl Into<Hsla>)>) -> Self {
		let stops = stops
			.into_iter()
			.map(|(at, color)| (at, wire::Prop::TextColor(rgba(color.into()))));
		Self::stops(BoundProp::TextColor, stops)
	}

	/// The radius of one of the element's corners.
	#[must_use]
	pub fn corner_radius(
		corner: Corner, stops: impl IntoIterator<Item = (f32, impl Into<AbsoluteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::CornerRadius(corner), absolute(stops))
	}

	/// The element's width, as [`w`](crate::Styled::w) gives it, which never goes below 0.
	#[must_use]
	pub fn width(stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>) -> Self {
		Self::lengths(BoundProp::Width, stops)
	}

	/// The element's height, as [`h`](crate::Styled::h) gives it, which never goes below 0.
	#[must_use]
	pub fn height(stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>) -> Self {
		Self::lengths(BoundProp::Height, stops)
	}

	/// The element's padding along one edge, which never goes below 0.
	#[must_use]
	pub fn padding(
		edge: Edge, stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::Padding(edge), stops)
	}

	/// The element's margin along one edge.
	#[must_use]
	pub fn margin(
		edge: Edge, stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::Margin(edge), stops)
	}

	/// The gap between the element's children along `axis`, as [`gap_x`](crate::Styled::gap_x)
	/// and [`gap_y`](crate::Styled::gap_y) give it, which never goes below 0.
	#[must_use]
	pub fn gap(
		axis: Axis, stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::Gap(axis), stops)
	}

	/// The width of the element's border along one edge, which never goes below 0. A border that
	/// takes room in layout moves what is in the element with it, as a padding does, and an
	/// [overlay](super::StyledExt::border_overlay) is only drawn with it.
	#[must_use]
	pub fn border_width(
		edge: Edge, stops: impl IntoIterator<Item = (f32, impl Into<AbsoluteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::BorderWidth(edge), absolute(stops))
	}

	/// How far along its edge the [gap](super::StyledExt::border_gap) in the element's border
	/// starts, which never goes below 0. The gap is along the edge that
	/// [`border_gap_edge`](super::StyledExt::border_gap_edge) gives.
	#[deprecated(
		note = "bind the place of a hole that `BlendMode::DestinationOut` cuts in a `layer`"
	)]
	#[must_use]
	pub fn border_gap_start(
		stops: impl IntoIterator<Item = (f32, impl Into<AbsoluteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::BorderGapStart, absolute(stops))
	}

	/// How long the [gap](super::StyledExt::border_gap) in the element's border is, which never
	/// goes below 0.
	#[deprecated(
		note = "bind the size of a hole that `BlendMode::DestinationOut` cuts in a `layer`"
	)]
	#[must_use]
	pub fn border_gap_length(
		stops: impl IntoIterator<Item = (f32, impl Into<AbsoluteLength>)>,
	) -> Self {
		Self::lengths(BoundProp::BorderGapLength, absolute(stops))
	}

	/// How far above its parent the element is, which casts its shadow, as
	/// [`elevation`](super::StyledExt::elevation) gives it, and which never goes below 0.
	#[must_use]
	pub fn elevation(stops: impl IntoIterator<Item = (f32, Pixels)>) -> Self {
		let stops = stops
			.into_iter()
			.map(|(at, elevation)| (at, wire::Prop::Elevation(elevation.into())));
		Self::stops(BoundProp::Elevation, stops)
	}

	/// The standard deviation of the blur that the element is drawn with, as
	/// [`blur`](super::StyledExt::blur) gives it, which never goes below 0.
	#[must_use]
	pub fn blur(stops: impl IntoIterator<Item = (f32, Pixels)>) -> Self {
		let stops = stops
			.into_iter()
			.map(|(at, deviation)| (at, wire::Prop::Blur(deviation.into())));
		Self::stops(BoundProp::Blur, stops)
	}

	/// Whether the element is hidden, as [`invisible`](crate::Styled::invisible) hides it: while
	/// the value is at `number`, and not otherwise.
	///
	/// # Panics
	///
	/// Panics if `number` is not a finite number.
	#[must_use]
	pub fn hidden_at(number: f32) -> Self {
		assert!(
			number.is_finite(),
			"an element is hidden at a finite number"
		);
		Self {
			prop: BoundProp::Hidden,
			mapping: MappingBuf::HiddenAt(number),
			in_rems: None,
		}
	}

	fn lengths(
		prop: BoundProp, stops: impl IntoIterator<Item = (f32, impl Into<DefiniteLength>)>,
	) -> Self {
		let stops = stops.into_iter().map(|(at, length)| (at, length.into()));
		let stops: Vec<(f32, DefiniteLength)> = stops.collect();
		let mapping = prop.length_mapping(&stops, DEFAULT_REM_SIZE);
		let in_rems = stops
			.iter()
			.any(|(_, length)| matches!(length, DefiniteLength::Absolute(AbsoluteLength::Rems(_))));
		Self {
			prop,
			mapping,
			in_rems: in_rems.then_some(stops),
		}
	}

	fn stops<'a>(prop: BoundProp, stops: impl Iterator<Item = (f32, wire::Prop<'a>)>) -> Self {
		Self {
			prop,
			mapping: mapping(stops),
			in_rems: None,
		}
	}

	/// The mapping in a window whose rem size is `rem_size`.
	fn into_mapping(self, rem_size: Pixels) -> MappingBuf {
		match self.in_rems {
			Some(stops) if rem_size != DEFAULT_REM_SIZE => {
				self.prop.length_mapping(&stops, rem_size)
			}
			_ => self.mapping,
		}
	}
}

fn absolute(
	stops: impl IntoIterator<Item = (f32, impl Into<AbsoluteLength>)>,
) -> impl Iterator<Item = (f32, AbsoluteLength)> {
	stops.into_iter().map(|(at, length)| (at, length.into()))
}

fn mapping<'a>(mut stops: impl Iterator<Item = (f32, wire::Prop<'a>)>) -> MappingBuf {
	let (at, first) = stops.next().expect("a binding has at least one stop");
	let mut buf = StopsBuf::new(at, first);
	for (at, value) in stops {
		buf.push(at, value);
	}
	MappingBuf::Stops(buf)
}

impl BoundProp {
	fn length_mapping(self, stops: &[(f32, DefiniteLength)], rem_size: Pixels) -> MappingBuf {
		mapping(stops.iter().map(|&(at, length)| {
			let prop = self.at_length(definite_length(length, rem_size));
			(
				at,
				prop.expect("each constructor takes only lengths that its prop can be"),
			)
		}))
	}

	/// The prop at `length`, or `None` if it cannot be that.
	fn at_length(self, length: wire::DefiniteLength) -> Option<wire::Prop<'static>> {
		use wire::Prop;

		let dp = || match length {
			wire::DefiniteLength::Dp(dp) => Some(dp),
			wire::DefiniteLength::Fraction(_) => None,
		};
		Some(match self {
			Self::TranslateX => Prop::TranslateX(length),
			Self::TranslateY => Prop::TranslateY(length),
			Self::Width => Prop::Width(length.into()),
			Self::Height => Prop::Height(length.into()),
			Self::Padding(Edge::Top) => Prop::PaddingTop(length),
			Self::Padding(Edge::Right) => Prop::PaddingRight(length),
			Self::Padding(Edge::Bottom) => Prop::PaddingBottom(length),
			Self::Padding(Edge::Left) => Prop::PaddingLeft(length),
			Self::Margin(Edge::Top) => Prop::MarginTop(length.into()),
			Self::Margin(Edge::Right) => Prop::MarginRight(length.into()),
			Self::Margin(Edge::Bottom) => Prop::MarginBottom(length.into()),
			Self::Margin(Edge::Left) => Prop::MarginLeft(length.into()),
			Self::Gap(Axis::Horizontal) => Prop::ColumnGap(length),
			Self::Gap(Axis::Vertical) => Prop::RowGap(length),
			Self::CornerRadius(Corner::TopLeft) => Prop::TopLeftRadius(dp()?),
			Self::CornerRadius(Corner::TopRight) => Prop::TopRightRadius(dp()?),
			Self::CornerRadius(Corner::BottomRight) => Prop::BottomRightRadius(dp()?),
			Self::CornerRadius(Corner::BottomLeft) => Prop::BottomLeftRadius(dp()?),
			Self::BorderWidth(Edge::Top) => Prop::BorderTopWidth(dp()?),
			Self::BorderWidth(Edge::Right) => Prop::BorderRightWidth(dp()?),
			Self::BorderWidth(Edge::Bottom) => Prop::BorderBottomWidth(dp()?),
			Self::BorderWidth(Edge::Left) => Prop::BorderLeftWidth(dp()?),
			Self::BorderGapStart => Prop::BorderGapStart(dp()?),
			Self::BorderGapLength => Prop::BorderGapLength(dp()?),
			Self::Opacity
			| Self::ScaleX
			| Self::ScaleY
			| Self::Rotate
			| Self::Background
			| Self::BorderColor
			| Self::TextColor
			| Self::Elevation
			| Self::Blur
			| Self::Hidden
			| Self::Drawing => return None,
		})
	}

	fn is_set_in(self, style: &StyleRefinement) -> bool {
		match self {
			Self::Opacity => style.opacity.is_some(),
			Self::TranslateX => style.translate.x.is_some(),
			Self::TranslateY => style.translate.y.is_some(),
			Self::ScaleX => style.scale.width.is_some(),
			Self::ScaleY => style.scale.height.is_some(),
			Self::Rotate => style.rotate.is_some(),
			Self::Background => style.background.is_some(),
			Self::BorderColor => style.border_color.is_some(),
			Self::TextColor => style.text.color.is_some(),
			Self::CornerRadius(Corner::TopLeft) => style.corner_radii.top_left.is_some(),
			Self::CornerRadius(Corner::TopRight) => style.corner_radii.top_right.is_some(),
			Self::CornerRadius(Corner::BottomRight) => style.corner_radii.bottom_right.is_some(),
			Self::CornerRadius(Corner::BottomLeft) => style.corner_radii.bottom_left.is_some(),
			Self::Width => style.size.width.is_some(),
			Self::Height => style.size.height.is_some(),
			Self::Padding(Edge::Top) => style.padding.top.is_some(),
			Self::Padding(Edge::Right) => style.padding.right.is_some(),
			Self::Padding(Edge::Bottom) => style.padding.bottom.is_some(),
			Self::Padding(Edge::Left) => style.padding.left.is_some(),
			Self::Margin(Edge::Top) => style.margin.top.is_some(),
			Self::Margin(Edge::Right) => style.margin.right.is_some(),
			Self::Margin(Edge::Bottom) => style.margin.bottom.is_some(),
			Self::Margin(Edge::Left) => style.margin.left.is_some(),
			Self::Gap(Axis::Horizontal) => style.gap.width.is_some(),
			Self::Gap(Axis::Vertical) => style.gap.height.is_some(),
			Self::BorderWidth(Edge::Top) => style.border_widths.top.is_some(),
			Self::BorderWidth(Edge::Right) => style.border_widths.right.is_some(),
			Self::BorderWidth(Edge::Bottom) => style.border_widths.bottom.is_some(),
			Self::BorderWidth(Edge::Left) => style.border_widths.left.is_some(),
			Self::BorderGapStart => style.border_gap_start.is_some(),
			Self::BorderGapLength => style.border_gap_length.is_some(),
			Self::Elevation => style.elevation.is_some(),
			Self::Blur => style.blur.is_some(),
			Self::Hidden => style.visibility.is_some(),
			Self::Drawing => false,
		}
	}
}

/// What this engine adds to [`InteractiveElement`]: props that follow a [`DrivenValue`].
pub trait DrivenElement: InteractiveElement {
	/// Has `value` give the element the prop that `bound` names, from the host, on each frame the
	/// value changes. A later binding of the same prop replaces this one.
	///
	/// A bound prop gets its value from the binding alone: no value of the element's own, none
	/// while it is pressed, no transition, entrance or exit, and no length from a frame. A debug
	/// build panics when it renders an element that gives a bound prop a value in its style, its
	/// active style, its entrance or its exit, a transition, or a length from a frame.
	#[must_use]
	fn bind(mut self, value: &Entity<DrivenValue>, bound: Bound) -> Self {
		ElementBinding {
			value: value.clone(),
			across: None,
			bound,
		}
		.add_to(&mut self.interactivity().extras_mut().bindings);
		self
	}

	/// Has the host move `value` to 1 while the element is pressed, and back to 0 once it is not,
	/// as [`DrivenValue::pressed`] says, whether or not the app thread is free. Several elements
	/// can press one value, which is then at 1 while any of them is pressed. Android presses the
	/// element as it does one with an [`active`](crate::StatefulInteractiveElement::active) style,
	/// so the element takes clicks.
	///
	/// # Panics
	///
	/// Panics when the element renders if `value` is not [`pressed`](DrivenValue::pressed).
	#[must_use]
	fn presses(mut self, value: &Entity<DrivenValue>) -> Self {
		self.interactivity().extras_mut().press.add(value.clone());
		self
	}

	/// Has the host move a value with the finger as `drag` says, whether or not the app thread
	/// is free. A later drag replaces this one. Of the elements under a finger, the innermost
	/// whose drag is along the axis the finger moves further along takes the touch, once the
	/// finger has moved past touch slop. A view in the element that scrolls along the drag's axis
	/// does not scroll, as the drag takes the touch first, unless the drag lets it scroll at a
	/// bound, as [`Drag::scrolls_content_at`] says, and one that scrolls across it keeps a touch it
	/// took. A drag with another [across](Drag::across) it is along both axes.
	///
	/// # Panics
	///
	/// Panics when the element renders if the drag's value is not [free](DrivenValue::free), one
	/// of its snap points is outside its bounds, or it lets content scroll at a bound and the
	/// element is itself a list or scrolls.
	#[must_use]
	fn drag(mut self, drag: Drag) -> Self {
		self.interactivity().extras_mut().drag = Some(drag);
		self
	}

	/// Has the host move values with two fingers as `pinch` says, whether or not the app thread is
	/// free. A later pinch replaces this one. Of the elements under both fingers, the innermost that
	/// declares a pinch is the one they pinch, unless another element that drags or scrolls took the
	/// touch first. On an element that also [drags](Self::drag), the pinch ends the drag.
	///
	/// # Panics
	///
	/// Panics when the element renders if the pinch moves no value, the same one twice, or one that
	/// is not [free](DrivenValue::free).
	#[must_use]
	fn pinch(mut self, pinch: Pinch) -> Self {
		self.interactivity().extras_mut().pinch = Some(Box::new(pinch));
		self
	}
}

impl<E: InteractiveElement> DrivenElement for E {}

/// A prop of an element and the value it follows, and the second value `across` that it follows
/// if it follows two, as the element is given it.
#[derive(Debug)]
pub(crate) struct ElementBinding {
	value: Entity<DrivenValue>,
	across: Option<Entity<DrivenValue>>,
	bound: Bound,
}

/// A prop of a node and the value it follows, and the second value `across` that it follows if it
/// follows two, as the tree keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NodeBinding {
	value: Entity<DrivenValue>,
	across: Option<Entity<DrivenValue>>,
	id: ValueId,
	mapping: MappingBuf,
}

impl ElementBinding {
	/// Adds this binding to `bindings`, in place of any binding they had of its prop.
	pub(crate) fn add_to(self, bindings: &mut Vec<Self>) {
		bindings.retain(|binding| binding.bound.prop != self.bound.prop);
		bindings.push(self);
	}

	/// The binding of a canvas's drawing to `value`, and to `across` if it follows two values,
	/// which move it through `drawings`.
	pub(crate) fn drawings(
		value: Entity<DrivenValue>, across: Option<Entity<DrivenValue>>, drawings: MappingBuf,
	) -> Self {
		Self {
			value,
			across,
			bound: Bound {
				prop: BoundProp::Drawing,
				mapping: drawings,
				in_rems: None,
			},
		}
	}

	/// The binding of a node that shows an element whose style is `style`, each of `states` while
	/// it is pressed or its focus is visible, `entrance` where its entrance starts and `exit` where
	/// its exit goes, whose props move as `transitions` say and take lengths from frames as
	/// `frame_lengths` say, in a window whose rem size is `rem_size`.
	///
	/// # Panics
	///
	/// Panics in a debug build if one of the styles gives the prop a value of its own, a
	/// transition moves it, or it takes a length from a frame.
	#[expect(
		clippy::too_many_arguments,
		reason = "a debug build checks the binding against each other source of the prop's value"
	)]
	pub(crate) fn lower<'style>(
		self, style: &StyleRefinement, states: impl IntoIterator<Item = &'style StyleRefinement>,
		entrance: Option<&StyleRefinement>, exit: Option<&StyleRefinement>,
		transitions: &[(Animated, Timing)], frame_lengths: &[wire::FrameLength], rem_size: Pixels,
		cx: &App,
	) -> NodeBinding {
		let prop = self.bound.prop;
		debug_assert!(
			!prop.is_set_in(style),
			"the element's {prop:?} is bound to a value, so its style gives it no other value"
		);
		debug_assert!(
			!states.into_iter().any(|state| prop.is_set_in(state)),
			"the element's {prop:?} is bound to a value, so it has no other value while pressed or \
			 focused"
		);
		debug_assert!(
			!entrance.is_some_and(|entrance| prop.is_set_in(entrance)),
			"the element's {prop:?} is bound to a value, so its entrance starts it from no other"
		);
		debug_assert!(
			!exit.is_some_and(|exit| prop.is_set_in(exit)),
			"the element's {prop:?} is bound to a value, so its exit takes it to no other"
		);
		let binding = NodeBinding {
			id: cx.read_untracked(&self.value).id(),
			value: self.value,
			across: self.across,
			mapping: self.bound.into_mapping(rem_size),
		};
		debug_assert!(
			!transitions
				.iter()
				.any(|(animated, _)| animated.props().contains(&binding.prop())),
			"the element's {prop:?} is bound to a value, so no transition moves it"
		);
		debug_assert!(
			!frame_lengths
				.iter()
				.any(|length| length.prop == binding.prop()),
			"the element's {prop:?} is bound to a value, so it takes no length from a frame"
		);
		binding
	}
}

impl NodeBinding {
	pub(crate) fn values(&self) -> impl Iterator<Item = &Entity<DrivenValue>> {
		iter::once(&self.value).chain(&self.across)
	}

	/// The entry of a `SetProps` that binds the prop.
	pub(crate) fn change(&self) -> PropChange<'_> {
		PropChange::Bind(self.binding())
	}

	pub(crate) fn prop(&self) -> wire::PropId {
		self.binding().prop()
	}

	fn binding(&self) -> Binding<'_> {
		Binding {
			value: self.id,
			mapping: self.mapping.as_mapping(),
		}
	}
}
