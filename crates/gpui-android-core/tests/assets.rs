//! An app has the assets of the source it was given.

use std::borrow::Cow;
use std::sync::mpsc;

use gpui::android::{self, Host};
use gpui::{App, Application, AssetSource, Result, SharedString};

struct NoViews;

impl Host for NoViews {
	fn submit(&mut self, _batch: Vec<u8>) {}
}

struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == "icons/star.svg").then_some(Cow::Borrowed(b"<svg/>")))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		Ok(if path == "icons" {
			vec!["icons/star.svg".into()]
		} else {
			vec![]
		})
	}
}

/// Runs the app that `configure` returns until its host is gone, which it is from the start, and
/// returns what `read` got from the app when it was launched.
fn launch<R: 'static>(
	configure: impl FnOnce(Application) -> Application, read: impl FnOnce(&mut App) -> R + 'static,
) -> R {
	let (event_sender, queue) = android::event_queue();
	drop(event_sender);
	android::connect(NoViews, queue);
	let (sender, launched) = mpsc::channel();
	configure(Application::new()).run(move |cx| {
		sender
			.send(read(cx))
			.expect("the receiver outlives the app");
	});
	launched
		.recv()
		.expect("`run` calls its callback before it returns")
}

#[test]
fn an_app_has_the_assets_of_the_source_it_was_given() {
	let (star, moon, icons) = launch(
		|app| app.with_assets(Icons),
		|cx| {
			let assets = cx.asset_source();
			(
				assets.load("icons/star.svg"),
				assets.load("icons/moon.svg"),
				assets.list("icons"),
			)
		},
	);

	assert_eq!(star.unwrap().as_deref(), Some(b"<svg/>".as_slice()));
	assert_eq!(moon.unwrap(), None);
	assert_eq!(icons.unwrap(), ["icons/star.svg"]);
}

#[test]
fn an_app_that_was_given_no_source_has_no_assets() {
	let (star, icons) = launch(
		|app| app,
		|cx| {
			let assets = cx.asset_source();
			(assets.load("icons/star.svg"), assets.list("icons"))
		},
	);

	assert_eq!(star.unwrap(), None);
	assert_eq!(icons.unwrap(), Vec::<SharedString>::new());
}
