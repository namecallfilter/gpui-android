//! The app reads and writes the clipboard, and asks the host to open URLs, give haptic feedback, show
//! toasts and load images ahead. The host registers the methods by these names and with these arguments.

use std::sync::Arc;

use gpui::android::{
	AppExt, HapticFeedback, HostError, HostEvent, HostRequest, TestApp, ToastDuration,
};
use gpui::{App, ClipboardEntry, ClipboardItem, ClipboardString, Image};

#[test]
fn the_clipboard_holds_the_last_item_written_and_its_metadata() {
	TestApp::new().update(|cx| {
		assert_eq!(cx.read_from_clipboard(), None);

		cx.write_to_clipboard("first".to_owned().into());
		cx.write_to_clipboard(ClipboardItem::new_string_with_json_metadata(
			"second".to_owned(),
			[1, 2],
		));
		let item = cx.read_from_clipboard().expect("an item was written");

		assert_eq!(item.text().as_deref(), Some("second"));
		assert_eq!(item.metadata().map(String::as_str), Some("[1,2]"));
		let [ClipboardEntry::String(string)] = item.entries() else {
			panic!("the item is one string, not {item:?}");
		};
		assert_eq!(string.metadata_json(), Some([1, 2]));
		assert_eq!(string.metadata_json::<String>(), None, "it is no string");
		assert_eq!(
			cx.read_from_clipboard(),
			Some(item),
			"reading leaves the item there"
		);
	});
}

#[test]
fn the_clipboard_says_whether_it_has_text_and_holds_a_sensitive_item_as_any() {
	TestApp::new().update(|cx| {
		assert!(!cx.has_clipboard_text());
		assert_eq!(cx.clipboard_mime_types(), Vec::<String>::new());

		cx.write_sensitive_to_clipboard(ClipboardItem::new_string("secret".to_owned()));

		assert!(cx.has_clipboard_text());
		assert_eq!(cx.clipboard_mime_types(), ["text/plain"]);
		assert_eq!(
			cx.read_from_clipboard().and_then(|item| item.text()),
			Some("secret".to_owned())
		);
	});
}

#[test]
fn a_string_with_no_metadata_is_the_same_item_however_it_is_made() {
	let text = || "text".to_owned();
	let item = ClipboardItem::new_string(text());

	assert_eq!(item.metadata(), None);
	assert_eq!(item.text(), Some(text()));
	assert_eq!(ClipboardItem::new_string(String::new()).text(), None);
	assert_eq!(ClipboardItem::from(text()), item);
	assert_eq!(
		ClipboardItem::from(ClipboardEntry::from(ClipboardString::new(text()))),
		item
	);
}

/// The method that `ask` has the host call, and its arguments.
fn asked(app: &mut TestApp, ask: impl FnOnce(&App)) -> (&'static str, String) {
	app.update(|cx| ask(cx));
	let requests = app.take_host_requests();
	let [
		HostRequest::Call {
			name, arguments, ..
		},
	] = &requests[..]
	else {
		panic!("the host is asked for one call, which goes on, not {requests:?}");
	};
	(name, arguments.clone())
}

#[test]
fn the_host_is_asked_to_load_ahead_only_the_images_that_it_loads_from_somewhere() {
	let mut app = TestApp::new();
	assert_eq!(
		asked(&mut app, |cx| cx
			.prefetch_image("https://example.com/cat.png")),
		(
			"gpui.prefetch_image",
			r#"{"uri":"https://example.com/cat.png"}"#.to_owned()
		)
	);

	app.update(|cx| {
		cx.prefetch_image("images/embedded.png");
		cx.prefetch_image(Arc::new(Image::empty()));
	});
	let requests = app.take_host_requests();
	assert!(requests.is_empty(), "{requests:?}");
}

#[test]
fn the_host_is_asked_to_open_urls_show_toasts_and_give_haptic_feedback() {
	let mut app = TestApp::new();

	let url = "https://example.com/?a=\"b\"";
	let arguments = r#"{"url":"https://example.com/?a=\"b\""}"#.to_owned();
	assert_eq!(
		asked(&mut app, |cx| cx.open_url(url)),
		("gpui.open_url", arguments.clone())
	);
	assert_eq!(
		asked(&mut app, |cx| cx.open_custom_tab(url)),
		("gpui.open_custom_tab", arguments)
	);

	for (duration, constant) in [(ToastDuration::Short, 0), (ToastDuration::Long, 1)] {
		assert_eq!(
			asked(&mut app, |cx| cx.show_toast("Saved", duration)),
			(
				"gpui.show_toast",
				format!(r#"{{"text":"Saved","duration":{constant}}}"#)
			)
		);
	}
	assert_eq!(
		asked(&mut app, |cx| cx
			.perform_haptic_feedback(HapticFeedback::Confirm)),
		(
			"gpui.perform_haptic_feedback",
			r#"{"feedback":16}"#.to_owned()
		)
	);
}

#[test]
fn the_app_goes_on_after_a_url_that_does_not_open() {
	let mut app = TestApp::new();
	app.update(|cx| cx.open_url("nothing:opens-this"));
	let [HostRequest::Call { request, .. }] = app.take_host_requests()[..] else {
		panic!("the host is asked to open the URL");
	};

	app.send(HostEvent::RequestFailed {
		request,
		error: HostError::Failed("android.content.ActivityNotFoundException".to_owned()),
	});

	assert_eq!(app.take_host_requests(), []);
	assert_eq!(
		asked(&mut app, |cx| cx.open_url("https://example.com")).0,
		"gpui.open_url"
	);
}
