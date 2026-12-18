//! An app adds fonts through its host, which says why it could not add them.

use std::borrow::Cow;
use std::sync::{Arc, mpsc};

use anyhow::bail;
use gpui::android::{self, Fonts, Host};
use gpui::{App, Application, Result};

/// A host that draws no views and no text.
struct NoViews;

impl Host for NoViews {
	fn submit(&mut self, _batch: Vec<u8>) {}
}

/// A host that draws no views, and sends each batch of fonts that it adds.
struct Typesetter(mpsc::Sender<Vec<Vec<u8>>>);

impl Host for Typesetter {
	fn submit(&mut self, _batch: Vec<u8>) {}

	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(Added(self.0.clone()))
	}
}

/// Fonts that send each batch added to them, and refuse a batch that holds a font with no bytes.
struct Added(mpsc::Sender<Vec<Vec<u8>>>);

impl Fonts for Added {
	fn add(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
		if let Some(empty) = fonts.iter().position(|font| font.is_empty()) {
			bail!("font {empty} has no bytes");
		}
		self.0
			.send(fonts.into_iter().map(Cow::into_owned).collect())
			.expect("the test outlives the app");
		Ok(())
	}
}

/// Runs an app on `host` until the host is gone, which it is from the start, and returns what
/// `read` got from the app when it was launched.
fn launch<R: 'static>(host: impl Host + 'static, read: impl FnOnce(&mut App) -> R + 'static) -> R {
	let (event_sender, queue) = android::event_queue();
	drop(event_sender);
	android::connect(host, queue);
	let (sender, launched) = mpsc::channel();
	Application::new().run(move |cx| {
		sender
			.send(read(cx))
			.expect("the receiver outlives the app");
	});
	launched
		.recv()
		.expect("`run` calls its callback before it returns")
}

#[test]
fn an_app_adds_fonts_through_its_host_and_hears_why_the_host_could_not_add_them() {
	let (sender, added) = mpsc::channel();
	let (fonts, unreadable) = launch(Typesetter(sender), |cx| {
		let text_system = cx.text_system();
		(
			text_system.add_fonts(vec![Cow::Borrowed(b"one"), Cow::Owned(b"two".to_vec())]),
			text_system.add_fonts(vec![Cow::Borrowed(b"three"), Cow::Borrowed(b"")]),
		)
	});

	fonts.unwrap();
	assert_eq!(unreadable.unwrap_err().to_string(), "font 1 has no bytes");
	assert_eq!(added.try_iter().collect::<Vec<_>>(), [[
		b"one".to_vec(),
		b"two".to_vec()
	]]);
}

#[test]
fn an_app_whose_host_draws_no_text_adds_fonts_to_nothing() {
	let added = launch(NoViews, |cx| {
		cx.text_system().add_fonts(vec![Cow::Borrowed(b"no font")])
	});

	added.unwrap();
}
