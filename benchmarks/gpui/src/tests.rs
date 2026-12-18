use futures_channel::oneshot;
use gpui::android::{HostEvent, HostRequest, RequestId, TestApp};
use gpui::material_symbols::MaterialSymbols;

use crate::{Screen, Shown, follow_intents, open};

fn tag(screen: Screen) -> &'static str {
	match screen {
		Screen::Hello => "count",
		Screen::News => "feed",
		Screen::Chat => "thread",
	}
}

fn reports(app: &mut TestApp) -> usize {
	app.take_host_requests()
		.into_iter()
		.filter(|request| {
			matches!(request, HostRequest::Call {
				name: "bench.report_fully_drawn",
				..
			})
		})
		.count()
}

fn start() -> (TestApp, RequestId) {
	let mut app = TestApp::with_assets(MaterialSymbols);
	app.update(follow_intents);
	let intents = app
		.take_host_requests()
		.into_iter()
		.find_map(|request| match request {
			HostRequest::OpenStream {
				request,
				name: "gpui.intents",
				..
			} => Some(request),
			_ => None,
		})
		.expect("the app follows the intents that start its Activities");
	(app, intents)
}

fn follow(app: &mut TestApp, intents: RequestId, link: Option<&str>) {
	let data = link.map_or("null".to_owned(), |link| format!(r#""{link}""#));
	app.send(HostEvent::StreamItem {
		request: intents,
		value: format!(r#"{{"action":"android.intent.action.VIEW","data":{data}}}"#),
	});
}

#[test]
fn each_link_opens_its_screen_and_a_new_activity_is_reported_drawn_again() {
	let (mut app, intents) = start();
	for (link, screen) in [
		(None, Screen::Hello),
		(Some("bench://chat"), Screen::Chat),
		(Some("bench://elsewhere"), Screen::Hello),
		(Some("bench://chat"), Screen::Chat),
	] {
		follow(&mut app, intents, link);
		assert!(
			app.find_tag(tag(screen)).is_some(),
			"{link:?} opens the {screen:?} screen"
		);
		assert_eq!(
			reports(&mut app),
			1,
			"the Activity that {link:?} starts hears that the {screen:?} screen is drawn"
		);
	}
	follow(&mut app, intents, Some("bench://news"));
	assert!(app.find_tag(tag(Screen::News)).is_some());
}

#[test]
fn the_feed_is_reported_drawn_once_its_stories_have_loaded() {
	let mut app = TestApp::with_assets(MaterialSymbols);
	let bench = app
		.update(|cx| open(Screen::News, cx))
		.expect("the app has no window yet");
	let (loaded, has_loaded) = oneshot::channel();
	let mut loaded = Some(loaded);
	let mut tell = move || {
		if let Some(loaded) = loaded.take() {
			let _ = loaded.send(());
		}
	};
	let _observing = app.update(|cx| {
		let news = match &bench.read(cx).shown {
			Shown::News { news, .. } => news.clone(),
			Shown::Hello(_) | Shown::Chat(_) => panic!("the window shows the feed"),
		};
		if news.read(cx).has_loaded() {
			tell();
		}
		cx.observe(&news, move |news, cx| {
			if news.read(cx).has_loaded() {
				tell();
			}
		})
	});
	app.block_on(has_loaded)
		.expect("the observer is kept until the stories load");

	assert_eq!(
		reports(&mut app),
		1,
		"the Activity hears once that the feed is drawn"
	);
}
