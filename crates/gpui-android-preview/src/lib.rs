//! Shows a gpui-android app's screen on a desktop, without Android, and acts on it as a user does:
//! the app runs in a [`TestApp`], [`Preview::svg`] draws what it sent its host as an SVG document,
//! which a browser opens and a test can compare, and [`Preview::png`] as a PNG image.
//! [`Preview::tree`] gives the nodes that the screen shows, where they are and what they are to the
//! user, and [`Preview::tap`] and the methods beside it act on them, with host events.
//!
//! The screen is laid out by the layout that the host runs, at one device pixel to the dp. Each
//! node's background, border, corners, opacity and text are drawn, as is a text input's text, and
//! a node that is hidden or not displayed is not. Overlays are drawn above the window's content,
//! the one mounted last on top, with their children where their layout puts them: an anchored
//! one's are not moved against the node it is anchored to. Text is measured with an average width
//! for each character, so its lines can break elsewhere than on a device, and it is drawn at the
//! start of each line, upright, plain and whole, in a sans-serif font. A PNG draws it in Roboto
//! Regular at any weight, and leaves out a character that Roboto has no glyph for, such as an emoji.
//! Images, SVGs, canvases, native views, list rows, shadows, gradients, transforms, the hint of a
//! text input and the runs of a text are not drawn, nothing is scrolled, and a prop that a driven
//! value moves keeps the value it was set to.
//!
//! A tap reaches the node that it would on a device that showed the screen as it is drawn, and has
//! the host report the click, input focus or touch outside an overlay that a device's would.
//! Unlike a device, it widens no small node's touch target, taps no clickable range of a text, and
//! reports no pointer going down or up, so no mouse listener hears it.
//!
//! ```
//! use gpui::prelude::*;
//! use gpui::{Window, WindowOptions, div, rgb};
//! use gpui_android_preview::Preview;
//!
//! struct Counter {
//! 	count: u32,
//! }
//!
//! impl Render for Counter {
//! 	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//! 		let add = cx.listener(|counter: &mut Self, _, _, cx| {
//! 			counter.count += 1;
//! 			cx.notify();
//! 		});
//! 		let count = format!("Count: {}", self.count);
//! 		div()
//! 			.size_full()
//! 			.bg(rgb(0x1e_1f22))
//! 			.child(div().id("add").on_click(add).child(count))
//! 	}
//! }
//!
//! let mut preview = Preview::new(200., 100.);
//! preview
//! 	.app()
//! 	.update(|cx| {
//! 		cx.open_window(WindowOptions::default(), |_, cx| {
//! 			cx.new(|_| Counter { count: 0 })
//! 		})
//! 	})
//! 	.expect("the app has no window yet");
//! assert!(preview.svg().contains(">Count: 0</text>"));
//!
//! preview.tap_text("Count: 0")?;
//!
//! let tree = preview.tree().expect("the app has a window");
//! assert!(
//! 	tree.find(|node| node.text.as_deref() == Some("Count: 1"))
//! 		.is_some()
//! );
//! assert!(preview.png(2.).starts_with(b"\x89PNG"));
//! # Ok::<(), gpui_android_preview::Error>(())
//! ```

mod error;
mod look;
mod png;
mod scene;
mod screen;
mod semantics;
mod view_node;

use gpui::android::{Environment, TestApp};
use gpui::{px, size};
use gpui_android_layout::Size;
use gpui_android_wire::Batch;
pub use gpui_android_wire::{NodeId, NodeKind, Role, Toggled};

pub use crate::error::{Error, Query};
use crate::scene::Scene;
use crate::screen::{End, Screen, Tap};
pub use crate::view_node::{Rect, ViewNode};

/// An app on a screen of a given size, whose screen can be drawn and acted on at any time.
///
/// Each method draws or acts on the screen as the app last left it: what it sent its host since
/// is applied first.
pub struct Preview {
	app: TestApp,
	scene: Scene,
	size: Size<f32>,
}

impl Preview {
	/// Creates an app with no window, on a screen `width` dp wide and `height` dp tall.
	#[must_use]
	pub fn new(width: f32, height: f32) -> Self {
		let mut app = TestApp::new();
		app.environment_changed(Environment {
			viewport_size: size(px(width), px(height)),
			..Environment::default()
		});
		Self {
			app,
			scene: Scene::default(),
			size: Size { width, height },
		}
	}

	/// The app, to open a window in and to send host events to. Its batches are the preview's to
	/// take.
	pub fn app(&mut self) -> &mut TestApp {
		&mut self.app
	}

	/// Draws the screen as an SVG document as large as the screen.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	#[must_use]
	pub fn svg(&mut self) -> String {
		self.apply_batches();
		self.scene.svg(self.size)
	}

	/// Draws the screen as [`svg`](Self::svg) does, as a PNG image with `scale` pixels to the dp.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed, if `scale` is not above 0, or if the
	/// screen is too large to draw at that scale.
	#[must_use]
	pub fn png(&mut self, scale: f32) -> Vec<u8> {
		png::encode(&self.svg(), scale)
	}

	/// The nodes that the screen shows, from its root, where [`svg`](Self::svg) draws them, or
	/// `None` if it shows none. Its [`Display`](std::fmt::Display) writes them as text, one to a
	/// line.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	#[must_use]
	pub fn tree(&mut self) -> Option<ViewNode> {
		self.screen().map(|screen| screen.tree)
	}

	/// Taps the screen at (`x`, `y`), in dp from its top left corner, as a user would.
	///
	/// The tap reaches the top node there that takes a touch: a clickable node, which it clicks, a
	/// text input, which takes input focus, or a node that scrolls or occludes what is beneath it,
	/// or a text that is selectable, which reports nothing. A tap outside an overlay that is not
	/// modal is reported to it as the tap goes down, and goes on to what is beneath it. A tap
	/// outside the topmost modal overlay is reported to it alone. Where what an overlay hears of the
	/// tap moves the node that the tap reached from under it, the tap clicks nothing, as on a
	/// device.
	///
	/// # Errors
	///
	/// Returns [`Error::NothingAt`] if the tap has the host report nothing.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn tap(&mut self, x: f32, y: f32) -> Result<(), Error> {
		let tap = self
			.screen()
			.map(|screen| screen.tap(x, y))
			.filter(|tap| !tap.outside.is_empty() || tap.end.is_some())
			.ok_or(Error::NothingAt { x, y })?;
		self.finish(x, y, tap);
		Ok(())
	}

	/// Taps the middle of the node whose test tag is `tag`, as [`tap`](Self::tap) does. A node
	/// beneath a modal overlay is not found, as a user cannot reach it.
	///
	/// # Errors
	///
	/// Returns [`Error::NotFound`] if no node that a user can reach has the tag, and
	/// [`Error::NotClickable`] if the tap would reach neither that node, nor a node in it, nor one it
	/// is in.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn tap_tag(&mut self, tag: &str) -> Result<(), Error> {
		self.tap_node(Query::Tag(tag.to_owned()))
	}

	/// Taps the middle of the text or text input whose text is `text`, as
	/// [`tap_tag`](Self::tap_tag) does: the first one in the top overlay that has one, or else in
	/// the window's content, depth first.
	///
	/// # Errors
	///
	/// As [`tap_tag`](Self::tap_tag).
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn tap_text(&mut self, text: &str) -> Result<(), Error> {
		self.tap_node(Query::Text(text.to_owned()))
	}

	/// Taps the middle of the node whose accessibility label is `label`, as
	/// [`tap_text`](Self::tap_text) finds and taps one.
	///
	/// # Errors
	///
	/// As [`tap_tag`](Self::tap_tag).
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn tap_label(&mut self, label: &str) -> Result<(), Error> {
		self.tap_node(Query::Label(label.to_owned()))
	}

	/// Has the user edit the text of the text input whose test tag is `tag`, or of the first text
	/// input in the node that has it, to `text`, with the cursor at its end. The input does not
	/// take focus, and its mask does not format the text.
	///
	/// # Errors
	///
	/// Returns [`Error::NotFound`] if no node that a user can reach has the tag, as
	/// [`tap_tag`](Self::tap_tag) finds it, and [`Error::NotEditable`] if it is no text input and
	/// has none in it, or the input is disabled or read only.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn enter_text(&mut self, tag: &str, text: &str) -> Result<(), Error> {
		let query = Query::Tag(tag.to_owned());
		let Some(screen) = self.screen() else {
			return Err(Error::NotFound(query));
		};
		let Some(tagged) = screen.find(|node| query.matches(node)) else {
			return Err(Error::NotFound(query));
		};
		let input = tagged
			.find(|node| node.kind == NodeKind::TextInput)
			.ok_or(Error::NotEditable(tagged.id))?;
		let revision = self
			.scene
			.edit(input.id, text)
			.ok_or(Error::NotEditable(input.id))?;
		self.app.edit_text(input.id, revision, text);
		Ok(())
	}

	/// Has the user go back, as with the back button: to the node shown with a back handler that
	/// was given last, but for those beneath a modal overlay.
	///
	/// # Errors
	///
	/// Returns [`Error::NoBackHandler`] if no node on the screen takes back.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn back(&mut self) -> Result<(), Error> {
		let node = self
			.screen()
			.and_then(|screen| screen.back_handler())
			.ok_or(Error::NoBackHandler)?;
		self.app.back(node, false);
		Ok(())
	}

	fn tap_node(&mut self, query: Query) -> Result<(), Error> {
		let Some(screen) = self.screen() else {
			return Err(Error::NotFound(query));
		};
		let Some(node) = screen.find(|node| query.matches(node)) else {
			return Err(Error::NotFound(query));
		};
		let (x, y) = node.bounds.center();
		let tap = screen.tap(x, y);
		let reaches_node = matches!(
			tap.end,
			Some(End::Click(reached) | End::Focus(reached))
				if screen.holds(reached, node.id) || screen.holds(node.id, reached)
		);
		if !reaches_node {
			return Err(Error::NotClickable(node.id));
		}
		self.finish(x, y, tap);
		Ok(())
	}

	/// Has the host report `tap`, at (`x`, `y`): the touches outside overlays as it goes down, and
	/// as it ends, what it ends in if a tap there ends in that still.
	fn finish(&mut self, x: f32, y: f32, tap: Tap) {
		let Tap { outside, mut end } = tap;
		for &overlay in &outside {
			self.app.click_outside(overlay);
		}
		if !outside.is_empty() {
			let now = self.screen().and_then(|screen| screen.tap(x, y).end);
			end = end.filter(|&end| now == Some(end));
		}
		match end {
			Some(End::Click(node)) => self.app.click(node),
			Some(End::Focus(node)) => self.app.focus_changed(Some(node)),
			Some(End::Outside(modal)) => self.app.click_outside(modal),
			None => {}
		}
	}

	fn screen(&mut self) -> Option<Screen> {
		self.apply_batches();
		self.scene.screen(self.size)
	}

	fn apply_batches(&mut self) {
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			self.scene.apply(&batch);
		}
	}
}
