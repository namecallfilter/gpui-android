//! A page in the `WebView` of the `gpui-android-webview` plugin, which buttons above it change. The
//! view loads each page from a `data:` URL, so the example needs no network.
//!
//! In its place the app can open a `WebPage` of the server that the device tests run, whose events,
//! cookies and scripts it shows.

use gpui::android::{HostCall, HostError, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Result, SharedString, Stateful, Task, Window, WindowHandle,
	WindowOptions, black, div, px, rgb, white,
};
use gpui_android_webview::{
	BrowsingData, PageEvent, UrlRule, WebPage, WebPageOptions, clear_browsing_data, cookies,
	set_cookie, web_view,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The titles of the pages that the buttons load, in their order.
pub const PAGES: [&str; 2] = ["One", "Two"];

const HOME: &str = "http://127.0.0.1:8319/";
const NEXT: &str = "http://127.0.0.1:8319/next";
const LOG_IN: &str = "http://127.0.0.1:8319/login";
const CALLBACK: &str = "http://127.0.0.1:8319/callback";
const API: &str = "http://127.0.0.1:8319/api/";
const MISSING: &str = "http://127.0.0.1:8319/missing";
/// No server listens on this port.
const UNREACHABLE: &str = "http://127.0.0.1:1/";

/// A script whose value differs each time a document is loaded.
const DESCRIBE: &str =
	"({ title: document.title, cookie: document.cookie, storage: !!window.localStorage, opened })";

/// The app's one screen.
#[derive(Debug)]
pub struct Pages {
	shown: &'static str,
	opened: Option<Opened>,
}

#[derive(Debug)]
struct Opened {
	page: WebPage,
	visited: SharedString,
	blocked: SharedString,
	requested: SharedString,
	loaded: SharedString,
	http_error: SharedString,
	answer: SharedString,
	_events: Task<()>,
}

impl Pages {
	fn open_page(&mut self, cx: &mut Context<Self>) {
		let (page, mut events) = WebPage::open(cx, &WebPageOptions {
			url: HOME,
			user_agent: Some("fixture"),
			dom_storage: true,
			block_urls: &[UrlRule::Endpoint(CALLBACK)],
			observe_requests: &[UrlRule::Prefix(API)],
			..WebPageOptions::default()
		});
		let events = cx.spawn(async move |pages, cx| {
			while let Some(event) = events.next().await {
				let event = event.expect("the plugin gives its own events");
				let told = pages.update(cx, |pages: &mut Self, cx| {
					if let Some(opened) = &mut pages.opened {
						opened.tell(event);
						cx.notify();
					}
				});
				if told.is_err() {
					return;
				}
			}
		});
		self.opened = Some(Opened {
			page,
			visited: "Visited: nothing".into(),
			blocked: "Blocked: nothing".into(),
			requested: "Requested: nothing".into(),
			loaded: "Loading".into(),
			http_error: "HTTP error: none".into(),
			answer: "Answer: none".into(),
			_events: events,
		});
	}

	fn buttons(&self, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
		let Some(Opened { page, .. }) = self.opened else {
			let mut buttons: Vec<_> = PAGES
				.map(|title| {
					button(cx, format!("Page {title}"), move |pages, _| {
						pages.shown = title;
					})
				})
				.into();
			buttons.push(button(cx, "Open", Self::open_page));
			return buttons;
		};
		vec![
			button(cx, "Close", |pages, _| pages.opened = None),
			button(cx, "Next", move |_, cx| tell(cx, page.load(cx, NEXT))),
			button(cx, "Log in", move |_, cx| tell(cx, page.load(cx, LOG_IN))),
			button(cx, "Missing", move |_, cx| tell(cx, page.load(cx, MISSING))),
			button(cx, "Unreachable", move |_, cx| {
				tell(cx, page.load(cx, UNREACHABLE));
			}),
			button(cx, "Reload", move |_, cx| tell(cx, page.reload(cx))),
			button(cx, "Back", move |_, cx| tell(cx, page.go_back(cx))),
			button(cx, "Can go back", move |_, cx| {
				let can = page.can_go_back(cx);
				answer(cx, async move { Ok(can.await?.to_string()) });
			}),
			button(cx, "Describe", move |_, cx| {
				let value = page.evaluate_javascript(cx, DESCRIBE);
				answer(cx, async move { Ok(value.await?.to_string()) });
			}),
			button(cx, "Cookies", |_, cx| {
				let cookies = cookies(cx, HOME);
				answer(cx, async move { Ok(cookies.await?.header().to_owned()) });
			}),
			button(cx, "Set cookie", |_, cx| {
				let set = set_cookie(cx, HOME, "theme=dark; Path=/");
				answer(cx, async move {
					set.await?;
					Ok("set".to_owned())
				});
			}),
			button(cx, "Clear", |_, cx| {
				let cleared = clear_browsing_data(cx, BrowsingData::ALL);
				answer(cx, async move {
					cleared.await?;
					Ok("cleared".to_owned())
				});
			}),
		]
	}
}

impl Opened {
	fn tell(&mut self, event: PageEvent) {
		match event {
			PageEvent::NavigationBlocked { url, main_frame } => {
				self.blocked = format!("Blocked: {url}, main frame {main_frame}").into();
			}
			PageEvent::Started { .. } => self.loaded = "Loading".into(),
			PageEvent::Visited { url, .. } => self.visited = format!("Visited: {url}").into(),
			PageEvent::Finished { .. } if self.loaded == "Loading" => self.loaded = "Loaded".into(),
			PageEvent::Failed { description, .. } => {
				self.loaded = format!("Failed: {description}").into();
			}
			PageEvent::HttpError { status, .. } => {
				self.http_error = format!("HTTP error: {status}").into();
			}
			PageEvent::Requested {
				url,
				method,
				headers,
			} => {
				let probe = headers.get("X-Probe").map_or("none", String::as_str);
				self.requested = format!("Requested: {method} {url}, probe {probe}").into();
			}
			PageEvent::RendererGone { .. } => self.loaded = "Gone".into(),
			PageEvent::Navigating { .. } | PageEvent::Finished { .. } | _ => {}
		}
	}

	fn lines(&self) -> [SharedString; 6] {
		[
			self.visited.clone(),
			self.blocked.clone(),
			self.requested.clone(),
			self.loaded.clone(),
			self.http_error.clone(),
			self.answer.clone(),
		]
	}
}

fn tell(cx: &App, call: HostCall<()>) {
	cx.foreground_executor().spawn(call).detach_and_log_err(cx);
}

fn answer(
	cx: &mut Context<Pages>, call: impl Future<Output = Result<String, HostError>> + 'static,
) {
	cx.spawn(async move |pages, cx| {
		let answer = call.await?;
		pages.update(cx, |pages, cx| {
			if let Some(opened) = &mut pages.opened {
				opened.answer = format!("Answer: {answer}").into();
				cx.notify();
			}
		})
	})
	.detach_and_log_err(cx);
}

fn button(
	cx: &mut Context<Pages>, label: impl Into<SharedString>,
	click: impl Fn(&mut Pages, &mut Context<Pages>) + 'static,
) -> Stateful<Div> {
	let label: SharedString = label.into();
	div()
		.id(label.clone())
		.p_2()
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.on_click(cx.listener(move |pages: &mut Pages, _, _, cx| {
			click(pages, cx);
			cx.notify();
		}))
		.child(label)
}

impl Render for Pages {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let shown = match &self.opened {
			Some(opened) => opened.page.view(),
			None => web_view(&format!(
				"data:text/html,<title>{0}</title><h1>Page {0}</h1>",
				self.shown
			)),
		};
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.text_color(black())
			.child(
				div()
					.flex()
					.flex_wrap()
					.gap_2()
					.p_2()
					.children(self.buttons(cx)),
			)
			.children(
				self.opened
					.as_ref()
					.map(Opened::lines)
					.into_iter()
					.flatten(),
			)
			.child(shown.w_full().flex_1().min_h(px(0.)))
	}
}

/// Opens the app's window, which shows the first page.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Pages>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|_| Pages {
			shown: PAGES[0],
			opened: None,
		})
	})
}
