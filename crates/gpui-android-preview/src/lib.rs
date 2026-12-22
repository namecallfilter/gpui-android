//! Shows a gpui-android app's screen on a desktop, without Android, and acts on it as a user does:
//! the app runs in a [`TestApp`], [`Preview::svg`] draws what it sent its host as an SVG document,
//! which a browser opens and a test can compare, and [`Preview::png`] as a PNG image.
//! [`Preview::tree`] gives the nodes that the screen shows, where they are and what they are to the
//! user, and [`Preview::tap`] and the methods beside it act on them, with host events.
//!
//! The screen is the window of the host that the app's user acts on, as
//! [`TestApp::host`] gives it, laid out by the layout that the host runs, at one device pixel to
//! the dp. Each node's background, border, corners, opacity and text are drawn, as is a text
//! input's text and an SVG node's path and document, and a node that is hidden or not displayed
//! is not. Overlays are drawn above the window's content, stacked by their z-index and then with
//! the one mounted last on top, with their children where their layout puts them: an anchored
//! one's are not moved against the node it is anchored to.
//! A list shows its rows one after another from its start, as many as fill it, which
//! the preview asks the app for as a host does. Text is measured with an average width for each
//! character, so its lines can break elsewhere than on a device, and it is drawn at the start of
//! each line, upright, plain and whole, in its font family or else a sans-serif font. A PNG draws
//! it in the [fonts added](Preview::add_font) or else Roboto Regular, at any weight, and leaves out
//! a character that the font has no glyph for, such as an emoji. Images, canvases, native views,
//! shadows, gradients, transforms, the hint of a text input and the runs of a text are not drawn,
//! a dashed border is drawn solid, nothing is blended, so what would only cut a hole is left out,
//! nothing is scrolled, and a prop that a driven value moves keeps the value it was set to.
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
mod list;
mod look;
mod png;
mod scene;
mod screen;
mod semantics;
mod view_node;

use std::collections::HashMap;

use gpui::android::{AttachmentId, Environment, TestApp};
use gpui::{AssetSource, px, size};
use gpui_android_layout::{Insets, Size};
use gpui_android_wire::Batch;
pub use gpui_android_wire::{NodeId, NodeKind, Role, Toggled};

pub use crate::error::{Error, Query};
use crate::png::Fonts;
use crate::scene::Scene;
use crate::screen::{End, Screen, Tap};
pub use crate::view_node::{Rect, ViewNode};

/// An app on a screen of a given size, whose screen can be drawn and acted on at any time.
///
/// Each method draws or acts on the screen as the app last left it: what it sent its hosts since
/// is applied first, with [`sync_batches`](Self::sync_batches).
pub struct Preview {
	app: TestApp,
	/// What the window of each host that the app sent a batch to shows.
	scenes: HashMap<AttachmentId, Scene>,
	size: Size<f32>,
	fonts: Fonts,
}

impl Preview {
	/// Creates an app with no window, on a screen `width` dp wide and `height` dp tall.
	#[must_use]
	pub fn new(width: f32, height: f32) -> Self {
		Self::with_assets(width, height, ())
	}

	/// Creates an app as [`new`](Self::new) does, whose assets are those of `assets`.
	#[must_use]
	pub fn with_assets(width: f32, height: f32, assets: impl AssetSource) -> Self {
		let environment = {
			let mut environment = Environment::default();
			environment.viewport_size = size(px(width), px(height));
			environment
		};
		Self::from_app(TestApp::with_assets(assets), environment)
	}

	/// Shows `app` on a screen in `environment`, which its host reports first, as
	/// [`set_environment`](Self::set_environment) has it. The screen is drawn from the batches that
	/// the app still holds, without those that a test took from it before.
	///
	/// # Panics
	///
	/// Panics as [`set_environment`](Self::set_environment) does.
	#[must_use]
	pub fn from_app(app: TestApp, environment: Environment) -> Self {
		let mut preview = Self {
			app,
			scenes: HashMap::new(),
			size: Size {
				width: 0.,
				height: 0.,
			},
			fonts: Fonts::default(),
		};
		preview.set_environment(environment);
		preview
	}

	/// The app, to open a window in and to send host events to. Its batches are the preview's to
	/// take, with [`sync_batches`](Self::sync_batches).
	pub fn app(&mut self) -> &mut TestApp {
		&mut self.app
	}

	/// Has the host report that its view or the screen changed to `environment`. The screen is as
	/// large as its viewport from here on, and the nodes that avoid the system bars or the keyboard
	/// are padded by its safe area and its keyboard inset.
	///
	/// # Panics
	///
	/// Panics if no host is attached, or the app sent a batch that is not well formed.
	pub fn set_environment(&mut self, environment: Environment) {
		let Environment {
			viewport_size,
			safe_area,
			window_insets,
			..
		} = &environment;
		self.size = Size {
			width: f32::from(viewport_size.width),
			height: f32::from(viewport_size.height),
		};
		let safe_area = Insets {
			top: f32::from(safe_area.top),
			right: f32::from(safe_area.right),
			bottom: f32::from(safe_area.bottom),
			left: f32::from(safe_area.left),
		};
		let keyboard = f32::from(window_insets.ime.bottom);
		if let Some(scene) = self.scene() {
			scene.set_insets(safe_area, keyboard);
		}
		self.app.environment_changed(environment);
	}

	/// Adds the faces of `font`, the data of a TrueType or an OpenType font or collection, to the
	/// fonts that [`png`](Self::png) draws text in: a text whose font family is a face's is drawn
	/// in that face.
	///
	/// # Panics
	///
	/// Panics if `font` has no face that can be read.
	pub fn add_font(&mut self, font: Vec<u8>) {
		self.fonts.add(font);
	}

	/// Draws the screen as an SVG document as large as the screen.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	#[must_use]
	pub fn svg(&mut self) -> String {
		let size = self.size;
		match self.scene() {
			Some(scene) => scene.svg(size),
			None => Scene::default().svg(size),
		}
	}

	/// Draws the screen as [`svg`](Self::svg) does, as a PNG image with `scale` pixels to the dp.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed, if `scale` is not above 0, or if the
	/// screen is too large to draw at that scale.
	#[must_use]
	pub fn png(&mut self, scale: f32) -> Vec<u8> {
		let svg = self.svg();
		self.fonts.encode(&svg, scale)
	}

	/// The first node on the screen that `query` finds, as [`tap_text`](Self::tap_text) finds one.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	#[must_use]
	pub fn find(&mut self, query: &Query) -> Option<ViewNode> {
		let screen = self.screen()?;
		screen.find(|node| query.matches(node)).cloned()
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
		let input = self.text_input(tag)?;
		let revision = self
			.scene()
			.and_then(|scene| scene.edit(input, text))
			.ok_or(Error::NotEditable(input))?;
		self.app.edit_text(input, revision, text);
		Ok(())
	}

	/// Has the user submit the text of the text input whose test tag is `tag`, or of the first
	/// text input in the node that has it, as with the action key of the keyboard.
	///
	/// # Errors
	///
	/// As [`enter_text`](Self::enter_text).
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn submit_text(&mut self, tag: &str) -> Result<(), Error> {
		let input = self.text_input(tag)?;
		let Self { app, scenes, .. } = self;
		let (revision, text) = app
			.host()
			.and_then(|host| scenes.get(&host)?.text_input(input))
			.ok_or(Error::NotEditable(input))?;
		app.submit_text(input, revision, text);
		Ok(())
	}

	/// Applies what the app sent its hosts since they were last applied, and returns those batches,
	/// oldest first: the app's [`take_batches`](TestApp::take_batches) would take them from the
	/// screen. Each method that draws or acts on the screen applies them first, and returns none,
	/// so a test that reads the batches calls this before such a method.
	///
	/// Each list on the screen that shows fewer rows than fill it asks the app for more first, as
	/// on a device, and the batches that answer are among those returned.
	///
	/// # Panics
	///
	/// Panics if the app sent a batch that is not well formed.
	pub fn sync_batches(&mut self) -> Vec<Vec<u8>> {
		let mut synced = Vec::new();
		loop {
			let batches = self.app.take_batches();
			for bytes in &batches {
				let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
				let scene = self.scenes.entry(batch.header().attachment).or_default();
				scene.apply(&batch);
			}
			synced.extend(batches);
			let Some(host) = self.app.host() else {
				return synced;
			};
			let scene = self.scenes.entry(host).or_default();
			let wanted = scene.wanted_rows(self.size);
			if wanted.is_empty() {
				return synced;
			}
			for (list, version, rows) in wanted {
				self.app.list_range(list, version, rows);
			}
		}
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

	/// The text input whose test tag is `tag`, or the first text input in the node that has it.
	fn text_input(&mut self, tag: &str) -> Result<NodeId, Error> {
		let query = Query::Tag(tag.to_owned());
		let tagged = self.find(&query).ok_or(Error::NotFound(query))?;
		let input = tagged
			.find(|node| node.kind == NodeKind::TextInput)
			.ok_or(Error::NotEditable(tagged.id))?;
		Ok(input.id)
	}

	fn screen(&mut self) -> Option<Screen> {
		let size = self.size;
		self.scene()?.screen(size)
	}

	/// The scene of the host that the user acts on, once the batches are synced.
	fn scene(&mut self) -> Option<&mut Scene> {
		self.sync_batches();
		let host = self.app.host()?;
		Some(self.scenes.entry(host).or_default())
	}
}
