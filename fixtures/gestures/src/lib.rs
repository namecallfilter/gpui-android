//! Touch gesture fixture exercising click, double-tap, long-press, 2D drag with snapping and
//! coasting, pinch-to-scale/rotate/pan, programmatic `DrivenValue` resets, a pad that claims
//! every finger of its touches as raw pointers inside a scrollable page, another that claims a
//! touch once it is held, and a film under controls that cover all of it and take touches on two
//! of them alone.

use std::time::Duration;

use gpui::android::{
	AccessibleElement, Bound, DoubleTapEvent, Drag, DragEnded, DrivenElement, DrivenValue,
	GestureElement, LongPressEvent, Pinch, Pointer, PointerAction, PointerClaim, PointerEvent,
	PointerEventElement, PointerOptions, SafeAreaElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, Axis, Div, Entity, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
	Point, Result, SharedString, Stateful, Window, WindowHandle, WindowOptions, div, px, rgb,
	white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const ACROSS: f32 = 240.;

const DOWN: f32 = 104.;

const PUCK: f32 = 56.;

const SCALES: (f32, f32) = (0.5, 4.);

const TURNS: f32 = 3600.;

const MOVES: f32 = 2000.;

const TRACK: f32 = 320.;
const STRIP: f32 = 400.;

const TILES: usize = 9;

const CONTROL: f32 = 80.;

/// The app's one screen.
#[derive(Debug)]
pub struct Gestures {
	made: Vec<SharedString>,
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
	dial: Turned,
	map: Turned,
	map_x: Entity<DrivenValue>,
	map_y: Entity<DrivenValue>,
	locked: bool,
	strip: Entity<DrivenValue>,
	pad: Pad,
	film: Entity<DrivenValue>,
	film_scale: Entity<DrivenValue>,
	slide_presses: usize,
}

/// The fingers of a pad's touch: how many were down at once, when and where the first came down, and
/// how far up it moved.
#[derive(Debug, Default)]
struct Pad {
	fingers: usize,
	since: Duration,
	from: f32,
	moved: f32,
}

#[derive(Debug)]
struct Turned {
	scale: Entity<DrivenValue>,
	rotation: Entity<DrivenValue>,
}

impl Turned {
	fn new(scaled: &'static str, turned: &'static str, cx: &mut Context<Gestures>) -> Self {
		Self {
			scale: Gestures::value(1., scaled, cx),
			rotation: Gestures::value(0., turned, cx),
		}
	}

	fn pinch(&self) -> Pinch {
		Pinch::new()
			.scale(&self.scale, SCALES.0..=SCALES.1)
			.rotate(&self.rotation)
	}

	fn square(&self, name: &'static str) -> Div {
		let (least, most) = SCALES;
		div()
			.flex_none()
			.size(px(160.))
			.p_4()
			.bg(rgb(0xbf_d8f2))
			.accessibility(|a| a.label(name))
			.bind(&self.scale, Bound::scale_x([(least, least), (most, most)]))
			.bind(&self.scale, Bound::scale_y([(least, least), (most, most)]))
			.bind(
				&self.rotation,
				Bound::rotate([(-TURNS, -TURNS), (TURNS, TURNS)]),
			)
			.child(name)
	}
}

/// Each sample of `pointer` in a move at `time`: how far above `from` it was, how hard it pressed, how
/// far it leaned and how long after `since` it was.
fn sensed(pointer: &Pointer, time: Duration, since: Duration, from: f32) -> String {
	let before = pointer.history.iter();
	let samples: Vec<_> = before
		.map(|past| (past.position, past.pressure, past.tilt, past.time))
		.chain([(pointer.position, pointer.pressure, pointer.tilt, time)])
		.map(|(position, pressure, tilt, time)| {
			let up = from - f32::from(position.y);
			let after = time.saturating_sub(since).as_millis();
			format!("{up:.0} by {pressure:.1} at {tilt:.1} after {after}")
		})
		.collect();
	samples.join("; ")
}

impl Gestures {
	fn new(cx: &mut Context<Self>) -> Self {
		Self {
			made: Vec::new(),
			x: Self::value(0., "Puck across", cx),
			y: Self::value(0., "Puck down", cx),
			dial: Turned::new("Dial scaled", "Dial turned", cx),
			map: Turned::new("Map scaled", "Map turned", cx),
			map_x: Self::value(0., "Map across", cx),
			map_y: Self::value(0., "Map down", cx),
			locked: false,
			strip: Self::value(0., "Strip", cx),
			pad: Pad::default(),
			film: Self::value(0., "Film across", cx),
			film_scale: Self::value(1., "Film scaled", cx),
			slide_presses: 0,
		}
	}

	fn pad(name: &'static str, claim: PointerClaim, cx: &Context<Self>) -> Div {
		let touched = cx.listener(move |gestures: &mut Self, event: &PointerEvent, _, cx| {
			let Pad {
				fingers,
				since,
				from,
				moved,
			} = &mut gestures.pad;
			let y = f32::from(event.pointer().position.y);
			match event.action {
				PointerAction::Down if event.pointers.len() == 1 => {
					(*fingers, *since, *from) = (1, event.time, y);
				}
				PointerAction::Down => *fingers = (*fingers).max(event.pointers.len()),
				PointerAction::Move => {
					*moved = *from - y;
					if event.modifiers.shift {
						for pointer in &event.pointers {
							let sensed = sensed(pointer, event.time, *since, *from);
							let made = format!("{name} sensed {}: {sensed}", pointer.id);
							gestures.made.push(made.into());
						}
						cx.notify();
					}
				}
				PointerAction::Up if event.pointers.len() == 1 => {
					let held = format!("{name} held {fingers} fingers and moved {moved:.0} up");
					gestures.made.push(held.into());
					cx.notify();
				}
				PointerAction::LongPress => {
					gestures.made.push(format!("{name} has the touch").into());
					cx.notify();
				}
				PointerAction::Cancel => {
					gestures.made.push(format!("{name} lost the touch").into());
					cx.notify();
				}
				_ => {}
			}
		});
		div()
			.flex_none()
			.h(px(160.))
			.bg(rgb(0xbf_d8f2))
			.accessibility(|a| a.label(name))
			.on_pointer_event(PointerOptions { claim }, touched)
	}

	fn value(number: f32, what: &'static str, cx: &mut Context<Self>) -> Entity<DrivenValue> {
		let value = cx.new(|cx| DrivenValue::free(number, cx));
		cx.subscribe(&value, move |gestures, _, ended, cx| {
			let made = match ended {
				DragEnded::Settled { number, .. } => format!("{what} to {number:.0}"),
				DragEnded::Cancelled(_) => format!("{what} stopped"),
			};
			gestures.made.push(made.into());
			cx.notify();
		})
		.detach();
		value
	}

	fn map(&self) -> Div {
		let Self { map_x, map_y, .. } = self;
		let along = |axis, value| {
			Drag::new(axis, value)
				.bounds(-MOVES..=MOVES)
				.travel(px(2. * MOVES))
		};
		self.map
			.square("Map")
			.bind(
				map_x,
				Bound::translate_x([(-MOVES, px(-MOVES)), (MOVES, px(MOVES))]),
			)
			.bind(
				map_y,
				Bound::translate_y([(-MOVES, px(-MOVES)), (MOVES, px(MOVES))]),
			)
			.drag(along(Axis::Horizontal, map_x).across(along(Axis::Vertical, map_y)))
			.when(!self.locked, |map| {
				map.pinch(self.map.pinch().pan(map_x, map_y))
			})
	}

	fn field(&self) -> Div {
		let Self { x, y, .. } = self;
		let across = along(Drag::new(Axis::Horizontal, x), ACROSS).snap_points([0., ACROSS]);
		let down = along(Drag::new(Axis::Vertical, y), DOWN);
		let puck = div()
			.size(px(PUCK))
			.bg(rgb(0x58_65f2))
			.accessibility(|a| a.label("Puck"))
			.bind(x, Bound::translate_x([(0., px(0.)), (ACROSS, px(ACROSS))]))
			.bind(y, Bound::translate_y([(0., px(0.)), (DOWN, px(DOWN))]))
			.drag(across.across(down))
			.child("Puck");
		div()
			.flex_none()
			.w(px(ACROSS + PUCK))
			.h(px(DOWN + PUCK))
			.bg(rgb(0xe0_e0e0))
			.accessibility(|a| a.label("Field"))
			.drag(
				along(Drag::position(Axis::Horizontal, x), ACROSS)
					.across(along(Drag::position(Axis::Vertical, y), DOWN)),
			)
			.child(puck)
	}

	fn track(&self) -> Div {
		let tiles = (0..TILES).map(|tile| {
			let color = if tile % 2 == 0 { 0x58_65f2 } else { 0xbf_d8f2 };
			div().flex_1().h_full().bg(rgb(color))
		});
		let drag = Drag::new(Axis::Horizontal, &self.strip)
			.bounds(0.0..=STRIP)
			.travel(px(-STRIP))
			.coast(1.);
		div()
			.flex_none()
			.w(px(TRACK))
			.h(px(64.))
			.overflow_hidden()
			.bg(rgb(0xe0_e0e0))
			.accessibility(|a| a.label("Track"))
			.drag(drag)
			.child(
				div()
					.flex()
					.flex_none()
					.w(px(TRACK + STRIP))
					.h_full()
					.accessibility(|a| a.label("Strip"))
					.bind(
						&self.strip,
						Bound::translate_x([(0., px(0.)), (STRIP, px(-STRIP))]),
					)
					.children(tiles),
			)
	}

	fn show<E: 'static>(
		what: impl Into<SharedString>, cx: &Context<Self>,
	) -> impl Fn(&E, &mut Window, &mut App) + 'static {
		let what = what.into();
		cx.listener(move |gestures, _: &E, _, cx| {
			gestures.made.push(what.clone());
			cx.notify();
		})
	}

	fn photo(cx: &Context<Self>) -> Stateful<Div> {
		Self::tapped(card("Photo"), "Photo", cx).child(
			div()
				.id("share")
				.on_click(Self::show("Photo shared", cx))
				.child("Share"),
		)
	}

	fn tapped(picture: Stateful<Div>, name: &'static str, cx: &Context<Self>) -> Stateful<Div> {
		let like = cx.listener(move |gestures: &mut Self, event: &DoubleTapEvent, _, cx| {
			let liked = format!("{name} liked{}", at(event.position));
			gestures.made.push(liked.into());
			cx.notify();
		});
		let hold = cx.listener(move |gestures: &mut Self, event: &LongPressEvent, _, cx| {
			let at = event.position.map_or_default(at);
			let held = format!("{name} held by {:?}{at}", event.source);
			gestures.made.push(held.into());
			cx.notify();
		});
		picture
			.on_click(Self::show(format!("{name} opened"), cx))
			.on_double_tap(like)
			.on_long_press(hold)
	}

	/// A card that takes double taps until a finger comes down on it a second time.
	fn slide(&self, cx: &Context<Self>) -> Stateful<Div> {
		let pressed = cx.listener(|gestures: &mut Self, _: &MouseDownEvent, _, cx| {
			gestures.slide_presses += 1;
			gestures.made.push("Slide pressed".into());
			cx.notify();
		});
		div()
			.id("slide")
			.flex_none()
			.h(px(96.))
			.bg(rgb(0xe0_e0e0))
			.accessibility(|a| a.label("Slide"))
			.on_mouse_down(MouseButton::Left, pressed)
			.on_click(Self::show("Slide opened", cx))
			.when(self.slide_presses < 2, |slide| {
				slide.on_double_tap(Self::show("Slide liked", cx))
			})
	}

	fn film(&self, cx: &Context<Self>) -> Div {
		let hovered = cx.listener(|gestures: &mut Self, hovered: &bool, _, cx| {
			if *hovered {
				gestures.made.push("Film hovered".into());
				cx.notify();
			}
		});
		let moved = cx.listener(|gestures: &mut Self, event: &MouseMoveEvent, _, cx| {
			if event.pressed_button.is_none() {
				gestures.made.push("Film moved over".into());
				cx.notify();
			}
		});
		let pointed = cx.listener(|gestures: &mut Self, event: &PointerEvent, _, cx| {
			if event.action == PointerAction::Hover {
				gestures.made.push("Film pointed at".into());
				cx.notify();
			}
		});
		let film = div()
			.id("film")
			.absolute()
			.inset_0()
			.bg(rgb(0xbf_d8f2))
			.accessibility(|a| a.label("Film"));
		let film = Self::tapped(film, "Film", cx)
			.on_hover(hovered)
			.on_mouse_move(moved)
			.on_pointer_event(PointerOptions::default(), pointed)
			.drag(
				Drag::new(Axis::Horizontal, &self.film)
					.bounds(-MOVES..=MOVES)
					.travel(px(2. * MOVES)),
			)
			.pinch(Pinch::new().scale(&self.film_scale, SCALES.0..=SCALES.1));
		let control = |name: &'static str| {
			div()
				.w(px(CONTROL))
				.h_full()
				.bg(rgb(0xe0_e0e0))
				.accessibility(|a| a.label(name))
		};
		// The opacity gives the controls a view of their own, where the host would else draw them flat.
		let controls = div()
			.absolute()
			.inset_0()
			.opacity(0.9)
			.flex()
			.justify_between()
			.child(
				control("Play")
					.id("play")
					.on_click(Self::show("Film played", cx)),
			)
			.child(control("Shade").occlude());
		div()
			.relative()
			.flex_none()
			.h(px(160.))
			.child(film)
			.child(controls)
	}
}

fn at(position: Point<Pixels>) -> String {
	format!(
		" at {:.0} {:.0}",
		f32::from(position.x),
		f32::from(position.y)
	)
}

fn along(drag: Drag, distance: f32) -> Drag {
	drag.bounds(0.0..=distance).travel(px(distance))
}

fn card(name: &'static str) -> Stateful<Div> {
	div()
		.id(name)
		.flex_none()
		.h(px(96.))
		.p_4()
		.bg(rgb(0xe0_e0e0))
		.accessibility(|a| a.label(name))
		.child(name)
}

impl Render for Gestures {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let made = if self.made.is_empty() {
			"No gesture yet".into()
		} else {
			self.made.join(", ")
		};
		let clear = cx.listener(|gestures: &mut Self, _, _, cx| {
			gestures.made.clear();
			gestures.locked = false;
			gestures.slide_presses = 0;
			let Self {
				x,
				y,
				dial,
				map,
				map_x,
				map_y,
				strip,
				..
			} = &*gestures;
			for value in [x, y, &dial.rotation, &map.rotation, map_x, map_y, strip] {
				value.update(cx, |value, cx| value.set(0., cx));
			}
			for value in [&dial.scale, &map.scale] {
				value.update(cx, |value, cx| value.set(1., cx));
			}
			cx.notify();
		});
		let center = cx.listener(|gestures: &mut Self, _, _, cx| {
			gestures
				.x
				.update(cx, |value, cx| value.set(ACROSS / 2., cx));
		});
		let fit = cx.listener(|gestures: &mut Self, _, _, cx| {
			gestures.map.scale.update(cx, |value, cx| value.set(1., cx));
		});
		let lock = cx.listener(|gestures: &mut Self, _, _, cx| {
			gestures.locked = !gestures.locked;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.child(div().id("made").p_4().on_click(clear).child(made))
			.child(
				div()
					.id("page")
					.flex()
					.flex_col()
					.flex_1()
					.gap_4()
					.p_4()
					.overflow_y_scroll()
					.child(Self::photo(cx))
					.child(card("Note").on_click(Self::show("Note opened", cx)))
					.child(self.field())
					.child(
						div()
							.flex()
							.flex_none()
							.gap_4()
							.child(div().id("center").on_click(center).child("Center"))
							.child(div().id("fit").on_click(fit).child("Fit"))
							.child(div().id("lock").on_click(lock).child("Lock")),
					)
					.child(
						div()
							.flex()
							.flex_none()
							.gap_4()
							.child(self.dial.square("Dial").pinch(self.dial.pinch()))
							.child(self.map()),
					)
					.child(self.track())
					.child(Self::pad("Pad", PointerClaim::OnDown, cx))
					.child(Self::pad("Held pad", PointerClaim::AfterLongPress, cx))
					.child(self.film(cx))
					.child(self.slide(cx))
					.child(div().flex_none().h(px(800.))),
			)
	}
}

/// Opens the app's window, with no gesture made.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Gestures>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Gestures::new))
}
