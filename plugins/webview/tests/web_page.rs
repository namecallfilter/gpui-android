//! A page is a stream that the host opens a `WebView` for and destroys it with, and its views and
//! methods name it by the id that the plugin gave it. Nothing secret is in what a value's `Debug`
//! writes.

use std::collections::BTreeMap;
use std::fmt::Debug;

use gpui::android::{HostError, HostEvent, HostRequest, RequestId, TestApp};
use gpui::prelude::*;
use gpui::{App, Window, WindowOptions, px, rgb, rgba, size};
use gpui_android_webview::{
	BrowsingData, ConsoleLevel, Cookies, HeadlessOptions, LoadRequest, PageEvent, PageTheme,
	UrlRule, WebPage, WebPageConfig, WebPageOptions, clear_browsing_data, cookies, set_cookie,
};
use gpui_android_wire::{Batch, Op, Prop, PropChange};
use serde_json::{Value, json};

const SECRET: &str = "s3cret";

/// What the app asked of the host since the last time, as the name and the arguments of each.
fn asked(app: &mut TestApp) -> Vec<(RequestId, &'static str, Value)> {
	app.take_host_requests()
		.into_iter()
		.map(|request| match request {
			HostRequest::Call {
				request,
				name,
				arguments,
			}
			| HostRequest::OpenStream {
				request,
				name,
				arguments,
			} => {
				let name = name
					.strip_prefix("io.github.namecallfilter.gpui.webview.")
					.expect("the plugin's names have its prefix");
				let arguments = serde_json::from_str(&arguments).expect("the arguments are JSON");
				(request, name, arguments)
			}
			other => panic!("the app made another request: {other:?}"),
		})
		.collect()
}

/// Has the app `call` the host, and answers it with `reply`.
fn answer<C: Future<Output = Result<T, HostError>> + 'static, T: 'static>(
	app: &mut TestApp, reply: &str, call: impl FnOnce(&App) -> C,
) -> (&'static str, Value, Result<T, HostError>) {
	let call = app.update(|cx| call(cx));
	let (request, name, arguments) = asked(app).pop().expect("the app called the host");
	app.send(HostEvent::Reply {
		request,
		value: reply.to_owned(),
	});
	(name, arguments, app.block_on(call))
}

#[test]
fn a_page_is_opened_as_its_options_say_and_closed_as_the_app_drops_its_events() {
	let mut app = TestApp::new();
	let (_, events) = app.update(|cx| {
		WebPage::open(cx, &WebPageOptions {
			url: "https://example.com/login?next=1#top",
			user_agent: Some("app/1"),
			dom_storage: true,
			block_urls: &[
				UrlRule::Endpoint("https://example.com/callback"),
				UrlRule::Prefix("myapp:"),
			],
			observe_requests: &[UrlRule::Contains("/api/")],
			theme: PageTheme::Dark,
			background_color: Some(rgb(0x11_22_33).into()),
			headless: Some(HeadlessOptions {
				size: Some(size(px(320.), px(480.5))),
			}),
			console_messages: true,
			tag: Some("login"),
			extras: Some(&json!({"account": 7})),
			init_scripts: &["window.app = true"],
			script_origins: &["https://example.com"],
		})
	});
	assert_eq!(asked(&mut app), [(
		RequestId(1),
		"events",
		json!({
			"page": 1,
			"url": "https://example.com/login?next=1#top",
			"user_agent": "app/1",
			"dom_storage": true,
			"block_urls": [{"endpoint": "https://example.com/callback"}, {"prefix": "myapp:"}],
			"observe_requests": [{"contains": "/api/"}],
			"theme": "dark",
			"background_color": "#112233ff",
			"headless": {"size": {"width": 320.0, "height": 480.5}},
			"console_messages": true,
			"tag": "login",
			"extras": {"account": 7},
			"init_scripts": ["window.app = true"],
			"script_origins": ["https://example.com"],
		})
	)]);

	drop(events);
	app.update(|_| {});
	assert_eq!(app.take_host_requests(), [HostRequest::Cancel {
		request: RequestId(1)
	}]);
}

#[test]
fn the_options_that_the_app_leaves_out_are_the_defaults() {
	let mut app = TestApp::new();
	let _page = app.update(|cx| {
		WebPage::open(cx, &WebPageOptions {
			url: "https://example.com/",
			..WebPageOptions::default()
		})
	});
	let (_, _, arguments) = asked(&mut app).pop().expect("the app opened the page");
	assert_eq!(
		arguments,
		json!({
			"page": 1,
			"url": "https://example.com/",
			"user_agent": null,
			"dom_storage": false,
			"block_urls": [],
			"observe_requests": [],
			"theme": "system",
			"background_color": null,
			"headless": null,
			"console_messages": false,
			"tag": null,
			"extras": null,
			"init_scripts": [],
			"script_origins": [],
		})
	);
}

#[test]
fn the_events_are_those_that_the_host_tells_of() {
	let url = || "https://example.com/a?b=1#c".to_owned();
	let told = [
		(
			json!({"event": "navigating", "url": url()}),
			PageEvent::Navigating { url: url() },
		),
		(
			json!({"event": "navigation_blocked", "url": url(), "main_frame": true}),
			PageEvent::NavigationBlocked {
				url: url(),
				main_frame: true,
			},
		),
		(
			json!({"event": "started", "url": url()}),
			PageEvent::Started { url: url() },
		),
		(
			json!({"event": "visited", "url": url(), "can_go_back": true}),
			PageEvent::Visited {
				url: url(),
				can_go_back: true,
			},
		),
		(
			json!({"event": "finished", "url": url()}),
			PageEvent::Finished { url: url() },
		),
		(
			json!({"event": "failed", "url": url(), "code": -2, "description": "net::ERR"}),
			PageEvent::Failed {
				url: url(),
				code: -2,
				description: "net::ERR".to_owned(),
			},
		),
		(
			json!({"event": "http_error", "url": url(), "status": 404}),
			PageEvent::HttpError {
				url: url(),
				status: 404,
			},
		),
		(
			json!({"event": "requested", "url": url(), "method": "GET", "headers": {"X-Id": "1"}}),
			PageEvent::Requested {
				url: url(),
				method: "GET".to_owned(),
				headers: BTreeMap::from([("X-Id".to_owned(), "1".to_owned())]),
			},
		),
		(
			json!({"event": "message", "data": "{\"ready\":1}", "origin": "https://example.com", "main_frame": false}),
			PageEvent::Message {
				data: r#"{"ready":1}"#.to_owned(),
				origin: "https://example.com".to_owned(),
				main_frame: false,
			},
		),
		(
			json!({"event": "title_changed", "title": "Home"}),
			PageEvent::TitleChanged {
				title: "Home".to_owned(),
			},
		),
		(
			json!({"event": "progress_changed", "progress": 40}),
			PageEvent::ProgressChanged { progress: 40 },
		),
		(
			json!({
				"event": "console_message",
				"level": "warning",
				"message": "hi",
				"source": url(),
				"line": 3,
			}),
			PageEvent::ConsoleMessage {
				level: ConsoleLevel::Warning,
				message: "hi".to_owned(),
				source: url(),
				line: 3,
			},
		),
		(
			json!({"event": "renderer_gone", "crashed": true}),
			PageEvent::RendererGone { crashed: true },
		),
	];

	let (values, expected): (Vec<Value>, Vec<PageEvent>) = told.into_iter().unzip();
	assert_eq!(events_of(&values), expected);
}

/// The events of a page whose host tells of each of `told` and then ends their stream.
fn events_of(told: &[Value]) -> Vec<PageEvent> {
	let mut app = TestApp::new();
	let (_, mut events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	let request = RequestId(1);
	for value in told {
		app.send(HostEvent::StreamItem {
			request,
			value: value.to_string(),
		});
	}
	app.send(HostEvent::StreamEnded { request });

	app.block_on(async move {
		let mut all = Vec::new();
		while let Some(event) = events.next().await {
			all.push(event.expect("the event is one of the crate's"));
		}
		all
	})
}

#[test]
fn each_page_names_itself_in_its_methods() {
	let mut app = TestApp::new();
	let ((first, _first), (page, _second)) = app.update(|cx| {
		let options = WebPageOptions::default();
		(WebPage::open(cx, &options), WebPage::open(cx, &options))
	});
	asked(&mut app);
	assert_eq!((first.id(), page.id()), (1, 2));

	let none = Ok(());
	assert_eq!(
		answer(&mut app, "null", |cx| page.load(cx, "https://example.com/")),
		(
			"load",
			json!({"page": 2, "kind": "url", "url": "https://example.com/", "headers": []}),
			none.clone()
		)
	);
	assert_eq!(
		answer(&mut app, "null", |cx| page.post_message(cx, "hi")),
		(
			"post_message",
			json!({"page": 2, "message": "hi"}),
			none.clone()
		)
	);
	let on_page = json!({"page": 2});
	assert_eq!(
		answer(&mut app, "null", |cx| page.reload(cx)),
		("reload", on_page.clone(), none.clone())
	);
	assert_eq!(
		answer(&mut app, "null", |cx| page.stop(cx)),
		("stop", on_page.clone(), none.clone())
	);
	assert_eq!(
		answer(&mut app, "null", |cx| page.go_back(cx)),
		("go_back", on_page.clone(), none.clone())
	);
	assert_eq!(
		answer(&mut app, "true", |cx| page.can_go_back(cx)),
		("can_go_back", on_page.clone(), Ok(true))
	);
	assert_eq!(
		answer(&mut app, "null", |cx| page.go_forward(cx)),
		("go_forward", on_page.clone(), none)
	);
	assert_eq!(
		answer(&mut app, "false", |cx| page.can_go_forward(cx)),
		("can_go_forward", on_page, Ok(false))
	);
}

#[test]
fn a_page_changes_the_settings_that_the_app_gives() {
	let mut app = TestApp::new();
	let (page, _events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	asked(&mut app);
	let config = |set: Value| {
		let mut config = json!({
			"page": 1,
			"theme": null,
			"background_color": null,
			"user_agent": null,
			"dom_storage": null,
			"text_zoom": null,
			"audio_muted": null,
			"media_playback_requires_gesture": null,
			"third_party_cookies": null,
		});
		config
			.as_object_mut()
			.expect("the config is an object")
			.extend(set.as_object().expect("the settings are an object").clone());
		("configure", config, Ok(()))
	};

	let everything = WebPageConfig {
		theme: Some(PageTheme::Dark),
		background_color: Some(rgba(0x11_22_33_44).into()),
		user_agent: Some(SECRET),
		dom_storage: Some(true),
		text_zoom: Some(150),
		audio_muted: Some(true),
		media_playback_requires_gesture: Some(false),
		third_party_cookies: Some(true),
	};
	assert_eq!(
		answer(&mut app, "null", |cx| page.configure(cx, &everything)),
		config(json!({
			"theme": "dark",
			"background_color": "#11223344",
			"user_agent": SECRET,
			"dom_storage": true,
			"text_zoom": 150,
			"audio_muted": true,
			"media_playback_requires_gesture": false,
			"third_party_cookies": true,
		}))
	);
	assert_hidden(
		&WebPageConfig {
			background_color: None,
			..everything
		},
		"WebPageConfig { theme: Some(Dark), background_color: None, user_agent: Some([redacted]), \
		 dom_storage: Some(true), text_zoom: Some(150), audio_muted: Some(true), \
		 media_playback_requires_gesture: Some(false), third_party_cookies: Some(true) }",
	);
	assert_eq!(
		answer(&mut app, "null", |cx| page.set_theme(cx, PageTheme::Light)),
		config(json!({"theme": "light"}))
	);
	assert_eq!(
		answer(&mut app, "null", |cx| {
			page.set_background_color(cx, rgba(0x11_22_33_44))
		}),
		config(json!({"background_color": "#11223344"}))
	);
}

#[test]
fn a_page_loads_a_url_with_headers_or_html_as_the_document_of_a_base_url() {
	let mut app = TestApp::new();
	let (page, _events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	asked(&mut app);

	let mut load = |request| answer(&mut app, "null", |cx| page.load(cx, request));
	assert_eq!(
		load(LoadRequest::Url {
			url: "https://example.com/",
			headers: &[("Authorization", "Bearer 1")],
		}),
		(
			"load",
			json!({
				"page": 1,
				"kind": "url",
				"url": "https://example.com/",
				"headers": [["Authorization", "Bearer 1"]],
			}),
			Ok(())
		)
	);
	assert_eq!(
		load(LoadRequest::Html {
			html: "<p>1</p>",
			base_url: Some("https://example.com/"),
			mime_type: None,
		}),
		(
			"load",
			json!({
				"page": 1,
				"kind": "html",
				"html": "<p>1</p>",
				"base_url": "https://example.com/",
				"mime_type": null,
			}),
			Ok(())
		)
	);

	let url = format!("https://example.com/{SECRET}");
	assert_hidden(
		&LoadRequest::Url {
			url: &url,
			headers: &[(SECRET, SECRET)],
		},
		"Url { url: [redacted], headers: [redacted] }",
	);
	assert_hidden(
		&LoadRequest::Html {
			html: SECRET,
			base_url: Some(&url),
			mime_type: Some("text/html"),
		},
		"Html { html: [redacted], base_url: Some([redacted]), mime_type: Some(\"text/html\") }",
	);
}

#[test]
fn a_script_returns_the_json_that_the_web_view_wrote() {
	let mut app = TestApp::new();
	let (page, _events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	asked(&mut app);

	let mut evaluate = |written: &str| {
		let reply = json!(written).to_string();
		answer(&mut app, &reply, |cx| page.evaluate_javascript(cx, "value"))
	};
	assert_eq!(
		evaluate(r#"{"title":"Home","open":[1,2.5]}"#),
		(
			"evaluate_javascript",
			json!({"page": 1, "script": "value"}),
			Ok(json!({"title": "Home", "open": [1, 2.5]}))
		)
	);
	assert_eq!(evaluate("\"null\"").2, Ok(json!("null")));
	assert_eq!(evaluate("null").2, Ok(Value::Null));
}

#[test]
fn the_cookies_are_read_by_name_set_and_cleared() {
	let mut app = TestApp::new();
	let url = "https://example.com/";

	let (name, arguments, read) = answer(&mut app, r#""id=a=b; flag; theme=dark""#, |cx| {
		cookies(cx, url)
	});
	assert_eq!((name, arguments), ("cookies", json!({"url": url})));
	let read = read.expect("the host answered");
	assert_eq!(read.iter().collect::<Vec<_>>(), [
		("id", "a=b"),
		("", "flag"),
		("theme", "dark")
	]);
	assert_eq!(read.get("theme"), Some("dark"));
	assert_eq!(read.get("none"), None);
	assert_eq!(read.header(), "id=a=b; flag; theme=dark");

	let (_, _, none) = answer(&mut app, "null", |cx| cookies(cx, url));
	let none = none.expect("the host answered");
	assert_eq!((none.iter().count(), none.header()), (0, ""));

	assert_eq!(
		answer(&mut app, "null", |cx| set_cookie(cx, url, "id=1; Secure")),
		(
			"set_cookie",
			json!({"url": url, "cookie": "id=1; Secure"}),
			Ok(())
		)
	);
	let cookies_only = BrowsingData {
		cookies: true,
		..BrowsingData::default()
	};
	assert_eq!(
		answer(&mut app, "null", |cx| clear_browsing_data(cx, cookies_only)),
		(
			"clear_browsing_data",
			json!({"cookies": true, "dom_storage": false, "cache": false}),
			Ok(())
		)
	);
	assert_eq!(
		answer(&mut app, "null", |cx| clear_browsing_data(
			cx,
			BrowsingData::ALL
		))
		.1,
		json!({"cookies": true, "dom_storage": true, "cache": true})
	);
}

#[test]
fn a_view_is_sent_the_page_that_it_shows() {
	let mut app = TestApp::new();
	let (page, _events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	app.update(|cx| {
		cx.open_window(WindowOptions::default(), move |_, cx| {
			cx.new(|_| Shows(page))
		})
	})
	.expect("the app has no window yet");
	let mut sent = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			if let Op::SetProps { props, .. } = op {
				sent.extend(props.filter_map(|change| match change {
					PropChange::Set(
						Prop::NativeViewName(value) | Prop::NativeViewArguments(value),
					) => Some(value.to_owned()),
					_ => None,
				}));
			}
		}
	}
	assert_eq!(sent, [
		"io.github.namecallfilter.gpui.webview.page",
		r#"{"page":1}"#
	]);
}

struct Shows(WebPage);

impl Render for Shows {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		self.0.view()
	}
}

#[test]
fn nothing_secret_is_in_the_debug_of_a_value() {
	let secret = || format!("https://example.com/{SECRET}?{SECRET}#{SECRET}");
	let url = secret();
	let rules = [
		UrlRule::Endpoint(&url),
		UrlRule::Prefix(&url),
		UrlRule::Contains(&url),
	];
	assert_hidden(
		&WebPageOptions {
			url: &url,
			user_agent: Some(SECRET),
			dom_storage: true,
			block_urls: &rules,
			observe_requests: &rules,
			theme: PageTheme::Dark,
			background_color: None,
			headless: Some(HeadlessOptions::default()),
			console_messages: true,
			tag: Some("login"),
			extras: Some(&json!({ "token": SECRET })),
			init_scripts: &[SECRET],
			script_origins: &["https://example.com"],
		},
		"WebPageOptions { url: [redacted], user_agent: Some([redacted]), dom_storage: true, \
		 block_urls: [Endpoint([redacted]), Prefix([redacted]), Contains([redacted])], \
		 observe_requests: [Endpoint([redacted]), Prefix([redacted]), Contains([redacted])], \
		 theme: Dark, background_color: None, headless: Some(HeadlessOptions { size: None }), \
		 console_messages: true, tag: Some(\"login\"), extras: Some([redacted]), \
		 init_scripts: [redacted], script_origins: [\"https://example.com\"] }",
	);

	for (event, shown) in [
		(
			PageEvent::Navigating { url: secret() },
			"Navigating { url: [redacted] }",
		),
		(
			PageEvent::NavigationBlocked {
				url: secret(),
				main_frame: true,
			},
			"NavigationBlocked { url: [redacted], main_frame: true }",
		),
		(
			PageEvent::Started { url: secret() },
			"Started { url: [redacted] }",
		),
		(
			PageEvent::Visited {
				url: secret(),
				can_go_back: true,
			},
			"Visited { url: [redacted], can_go_back: true }",
		),
		(
			PageEvent::Finished { url: secret() },
			"Finished { url: [redacted] }",
		),
		(
			PageEvent::Failed {
				url: secret(),
				code: -2,
				description: "net::ERR".to_owned(),
			},
			"Failed { url: [redacted], code: -2, description: \"net::ERR\" }",
		),
		(
			PageEvent::HttpError {
				url: secret(),
				status: 404,
			},
			"HttpError { url: [redacted], status: 404 }",
		),
		(
			PageEvent::Requested {
				url: secret(),
				method: "GET".to_owned(),
				headers: BTreeMap::from([(SECRET.to_owned(), SECRET.to_owned())]),
			},
			"Requested { url: [redacted], method: \"GET\", headers: [redacted] }",
		),
		(
			PageEvent::Message {
				data: SECRET.to_owned(),
				origin: "https://example.com".to_owned(),
				main_frame: true,
			},
			"Message { data: [redacted], origin: \"https://example.com\", main_frame: true }",
		),
		(
			PageEvent::TitleChanged {
				title: SECRET.to_owned(),
			},
			"TitleChanged { title: [redacted] }",
		),
	] {
		assert_hidden(&event, shown);
	}

	let read = Cookies::from(Some(format!("{SECRET}={SECRET}")));
	assert_eq!(read.get(SECRET), Some(SECRET));
	assert_hidden(&read, "Cookies([redacted])");
}

#[test]
fn nothing_secret_is_in_the_debug_of_a_call_or_in_its_error() {
	let mut app = TestApp::new();
	app.update(|cx| {
		let (page, events) = WebPage::open(cx, &WebPageOptions {
			url: SECRET,
			..WebPageOptions::default()
		});
		assert_hidden(&events, "HostItems { request: RequestId(1), .. }");
		assert_hidden(
			&page.load(cx, SECRET),
			"HostCall(HostItems { request: RequestId(2), .. })",
		);
		assert_hidden(
			&cookies(cx, SECRET),
			"HostCall(HostItems { request: RequestId(3), .. })",
		);
		assert_hidden(
			&set_cookie(cx, SECRET, SECRET),
			"HostCall(HostItems { request: RequestId(4), .. })",
		);
	});
	app.take_host_requests();

	let (page, _events) = app.update(|cx| WebPage::open(cx, &WebPageOptions::default()));
	asked(&mut app);
	let reply = json!(format!("\"{SECRET}")).to_string();
	let (.., value) = answer(&mut app, &reply, |cx| page.evaluate_javascript(cx, SECRET));
	let error = value.expect_err("the value is cut short");
	assert!(matches!(error, HostError::Value(_)));
	assert!(!format!("{error} {error:?}").contains(SECRET), "{error}");
}

#[test]
fn nothing_secret_is_in_the_debug_of_a_console_message() {
	assert_hidden(
		&PageEvent::ConsoleMessage {
			level: ConsoleLevel::Error,
			message: SECRET.to_owned(),
			source: format!("https://example.com/{SECRET}.js"),
			line: 3,
		},
		"ConsoleMessage { level: Error, message: [redacted], source: [redacted], line: 3 }",
	);
}

fn assert_hidden(value: &impl Debug, shown: &str) {
	assert_eq!(format!("{value:?}"), shown);
	assert!(!format!("{value:#?}").contains(SECRET));
}
