use std::fmt::{self, Debug, Formatter};

use gpui::android::{
	AppExt, HostCall, HostError, HostItems, HostMethod, HostStream, NativeView, native_view,
};
use gpui::{App, Global, Hsla, Pixels, Size};
use serde::Serialize;
use serde_json::Value;

use crate::{PageEvent, Redacted};

/// The name that the plugin's Android library registers the factory of a page's views as.
const PAGE_VIEW: &str = "io.github.namecallfilter.gpui.webview.page";

/// How a [`WebPage`] is opened.
#[derive(Clone, Copy, Default, Serialize)]
pub struct WebPageOptions<'a> {
	/// What the page loads first.
	pub url: &'a str,
	/// What the page says it is in its `User-Agent` header and to its scripts, or `None` for what
	/// the `WebView` says.
	pub user_agent: Option<&'a str>,
	/// Whether the page's scripts have DOM storage, such as `localStorage`, which many sites do not
	/// work without.
	pub dom_storage: bool,
	/// The URLs that the page is kept from going to, which are those that any of these rules match.
	/// Each is told of with a [`PageEvent::NavigationBlocked`].
	///
	/// Android asks before the page follows a link, a script or a redirect to a URL. It does not ask
	/// about one that the app itself loads, or about a form that is sent with `POST`, though it asks
	/// about where the answer redirects the page to. Of a frame within the page it asks only about
	/// URLs that are not `http:` or `https:`, so no rule keeps a frame from a web page.
	pub block_urls: &'a [UrlRule<'a>],
	/// The URLs whose requests the app is told of with a [`PageEvent::Requested`], which are those
	/// that any of these rules match. The `WebView` goes on with the requests as it does with others.
	pub observe_requests: &'a [UrlRule<'a>],
	/// Whether the page is light or dark, until [`WebPage::configure`] says otherwise.
	pub theme: PageTheme,
	/// What the page shows where it has drawn nothing, as before it draws its first document, or
	/// `None` for white, until [`WebPage::configure`] says otherwise.
	pub background_color: Option<Hsla>,
	/// Whether the page runs headless while no element shows it, and how: in a window of its own
	/// that is never shown, where its documents are visible to their scripts and get animation frames
	/// as they would on screen. The window keeps drawing them while the app is in the background, for
	/// as long as the page is open. Otherwise a page that no element shows is in no window: it has no
	/// size, its documents are hidden (`document.hidden`) and get no animation frames.
	pub headless: Option<HeadlessOptions>,
	/// Whether the app is told of what the page's scripts write to their console, with a
	/// [`PageEvent::ConsoleMessage`] for each message.
	pub console_messages: bool,
	/// The app's own name for the page, which the plugin's Android library gives the hooks on
	/// `WebViewPlugin` that the app's Kotlin code sets, with the page's `WebView`, so that they know
	/// which page it is.
	pub tag: Option<&'a str>,
	/// What else those hooks are given with the page's `WebView`, as JSON.
	pub extras: Option<&'a Value>,
	/// Scripts that run in each document of the page whose origin one of
	/// [`script_origins`](Self::script_origins) matches, in the main frame and in frames within it,
	/// before any script of the document's own.
	pub init_scripts: &'a [&'a str],
	/// The origins whose documents run [`init_scripts`](Self::init_scripts) and post messages to the
	/// app, each such as `https://example.com`, `https://*.example.com`, or `*` for every origin.
	///
	/// The scripts of those documents have a `gpui` object, whose `postMessage(text)` sends the app
	/// a [`PageEvent::Message`], and which is sent a `message` event, whose `data` is the text, for
	/// each [`WebPage::post_message`]. With no origins the page has neither the scripts nor the
	/// object.
	pub script_origins: &'a [&'a str],
}

/// How a headless [`WebPage`] runs while no element shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct HeadlessOptions {
	/// The size of the page's window, or `None` for that of the screen.
	pub size: Option<Size<Pixels>>,
}

/// Settings of a [`WebPage`] that [`WebPage::configure`] changes while it is open. Each that is
/// `None` stays as it is.
#[derive(Clone, Copy, Default, PartialEq, Serialize)]
pub struct WebPageConfig<'a> {
	/// Whether the page is light or dark, the document that it shows included.
	pub theme: Option<PageTheme>,
	/// What the page shows where it has drawn nothing, as before it draws a document or during
	/// overscroll.
	pub background_color: Option<Hsla>,
	/// What the page says it is in its `User-Agent` header and to its scripts from the next request
	/// on, or the `WebView`'s own if empty.
	pub user_agent: Option<&'a str>,
	/// Whether the page's scripts have DOM storage, such as `localStorage`.
	pub dom_storage: Option<bool>,
	/// The size of the page's text, in percent of what its documents ask for, which is 100 until
	/// this says otherwise.
	pub text_zoom: Option<u16>,
	/// Whether the page's audio is muted.
	pub audio_muted: Option<bool>,
	/// Whether the page's media start to play only once the user has touched the page, as they do
	/// until this says otherwise.
	pub media_playback_requires_gesture: Option<bool>,
	/// Whether the page's documents send and take the cookies of other sites, as a frame of another
	/// site does, which they do not until this says otherwise.
	pub third_party_cookies: Option<bool>,
}

impl Debug for WebPageConfig<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WebPageConfig")
			.field("theme", &self.theme)
			.field("background_color", &self.background_color)
			.field("user_agent", &self.user_agent.map(|_| Redacted))
			.field("dom_storage", &self.dom_storage)
			.field("text_zoom", &self.text_zoom)
			.field("audio_muted", &self.audio_muted)
			.field(
				"media_playback_requires_gesture",
				&self.media_playback_requires_gesture,
			)
			.field("third_party_cookies", &self.third_party_cookies)
			.finish()
	}
}

/// What a [`WebPage`] loads. A URL is one too:
///
/// ```
/// use gpui::App;
/// use gpui_android_webview::{LoadRequest, WebPage};
///
/// fn show(page: WebPage, cx: &App) {
/// 	let _home = page.load(cx, "https://example.com/");
/// 	let _hello = page.load(cx, LoadRequest::Html {
/// 		html: "<h1>Hello</h1>",
/// 		base_url: Some("https://example.com/"),
/// 		mime_type: None,
/// 	});
/// }
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum LoadRequest<'a> {
	/// The document at `url`, asked for with `headers`, as `(name, value)`, besides those that the
	/// `WebView` sends. The requests for what the document loads do not have them.
	Url {
		url: &'a str,
		headers: &'a [(&'a str, &'a str)],
	},
	/// `html` as the document at `base_url`, which its relative URLs are relative to and which its
	/// origin is that of, or at `about:blank` if `None`. Its MIME type is `mime_type`, or
	/// `text/html` if `None`.
	Html {
		html: &'a str,
		base_url: Option<&'a str>,
		mime_type: Option<&'a str>,
	},
}

impl<'a> From<&'a str> for LoadRequest<'a> {
	fn from(url: &'a str) -> Self {
		Self::Url { url, headers: &[] }
	}
}

impl Debug for LoadRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Url { .. } => f
				.debug_struct("Url")
				.field("url", &Redacted)
				.field("headers", &Redacted)
				.finish(),
			Self::Html {
				base_url,
				mime_type,
				..
			} => f
				.debug_struct("Html")
				.field("html", &Redacted)
				.field("base_url", &base_url.map(|_| Redacted))
				.field("mime_type", mime_type)
				.finish(),
		}
	}
}

impl Debug for WebPageOptions<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WebPageOptions")
			.field("url", &Redacted)
			.field("user_agent", &self.user_agent.map(|_| Redacted))
			.field("dom_storage", &self.dom_storage)
			.field("block_urls", &self.block_urls)
			.field("observe_requests", &self.observe_requests)
			.field("theme", &self.theme)
			.field("background_color", &self.background_color)
			.field("headless", &self.headless)
			.field("console_messages", &self.console_messages)
			.field("tag", &self.tag)
			.field("extras", &self.extras.map(|_| Redacted))
			.field("init_scripts", &Redacted)
			.field("script_origins", &self.script_origins)
			.finish()
	}
}

/// Whether a [`WebPage`] is light or dark: the CSS `prefers-color-scheme` that its documents are
/// given, by which those that have a dark theme choose it. The `WebView` darkens a dark page's
/// documents that have none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageTheme {
	/// Dark while the system's dark theme is on.
	#[default]
	System,
	Light,
	Dark,
}

/// Which URLs an option of a [`WebPage`] is about.
///
/// A rule is compared, letter by letter, with the whole URL as the `WebView` writes it, with its query
/// and its fragment. The `WebView` writes the scheme and host of a web URL in lower case and gives it a
/// path, so that `https://Example.com` is `https://example.com/`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum UrlRule<'a> {
	/// This URL, alone or with any query or fragment after it. It is the rule for a redirect URI:
	/// `https://example.com/callback` matches `https://example.com/callback?code=1` and
	/// `https://example.com/callback#token=1`, but not `https://example.com/callback-help`.
	Endpoint(&'a str),
	/// The URLs that start with this. `https://example.com/` matches every page of the host, where
	/// `https://example.com` would match those of `example.com.evil.test` as well, `myapp:` matches
	/// every URL of the scheme, and an empty prefix matches every URL.
	Prefix(&'a str),
	/// The URLs that have this anywhere in them, such as `#access_token=`.
	Contains(&'a str),
}

impl Debug for UrlRule<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let rule = match self {
			Self::Endpoint(_) => "Endpoint",
			Self::Prefix(_) => "Prefix",
			Self::Contains(_) => "Contains",
		};
		f.debug_tuple(rule).field(&Redacted).finish()
	}
}

/// A web page on the host, which is open while the [`PageEvent`] stream that [`WebPage::open`]
/// returned is: the host makes the page's `WebView` as the stream opens, and destroys it, with
/// whatever it is loading, as the stream closes.
///
/// The page stays as it is while no element shows it and as Android makes the Activity again, with
/// its history, what the user typed and what its scripts hold. The calls of its methods fail once it
/// is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WebPage {
	id: u64,
}

impl WebPage {
	/// Opens a page as `options` say, and returns it with the stream of its events, which keeps the
	/// page open for as long as the app keeps the stream. The page runs its JavaScript.
	pub fn open(cx: &mut App, options: &WebPageOptions<'_>) -> (Self, HostItems<PageEvent>) {
		let pages = cx.default_global::<Pages>();
		pages.last += 1;
		let page = Self { id: pages.last };
		let events = cx.open_host_stream(&Open {
			page: page.id,
			options,
		});
		(page, events)
	}

	/// The page's id, which no other page of the app has. The plugin's Android library names the page
	/// by it, as `WebViewPlugin.webView(pageId)` does, which returns the page's `WebView` to the app's
	/// Kotlin code.
	#[must_use]
	pub fn id(self) -> u64 {
		self.id
	}

	/// An element that shows the page. If several elements show one page, the last to be attached to
	/// a window has it.
	///
	/// The element is as large as its style makes it, and its style gives it a height, as that of a
	/// [`web_view`](crate::web_view) does.
	#[must_use]
	pub fn view(self) -> NativeView {
		native_view(PAGE_VIEW).arguments(&PageArguments { page: self.id })
	}

	/// Starts to load `request` in the page, which is a URL or a [`LoadRequest`].
	pub fn load<'a>(self, cx: &App, request: impl Into<LoadRequest<'a>>) -> HostCall<()> {
		cx.call_host(&Load {
			page: self.id,
			request: request.into(),
		})
	}

	/// Starts to load the page's document again.
	pub fn reload(self, cx: &App) -> HostCall<()> {
		cx.call_host(&Reload { page: self.id })
	}

	/// Stops what the page is loading.
	pub fn stop(self, cx: &App) -> HostCall<()> {
		cx.call_host(&Stop { page: self.id })
	}

	/// Takes the page back to the one before it in its history, if there is one. The `WebView` passes
	/// over those that a script moved on from before the user touched them.
	pub fn go_back(self, cx: &App) -> HostCall<()> {
		cx.call_host(&GoBack { page: self.id })
	}

	/// Returns whether the page's history has a page that [`go_back`](Self::go_back) takes it to.
	pub fn can_go_back(self, cx: &App) -> HostCall<bool> {
		cx.call_host(&CanGoBack { page: self.id })
	}

	/// Takes the page on to the one after it in its history, which [`go_back`](Self::go_back) left,
	/// if there is one.
	pub fn go_forward(self, cx: &App) -> HostCall<()> {
		cx.call_host(&GoForward { page: self.id })
	}

	/// Returns whether the page's history has a page that [`go_forward`](Self::go_forward) takes it
	/// to.
	pub fn can_go_forward(self, cx: &App) -> HostCall<bool> {
		cx.call_host(&CanGoForward { page: self.id })
	}

	/// Sends `message` to the `gpui` object of the page's main-frame document that last posted the
	/// app a [`PageEvent::Message`], as [`script_origins`](WebPageOptions::script_origins) tells.
	///
	/// The call fails if no document of the main frame has posted a message.
	pub fn post_message(self, cx: &App, message: &str) -> HostCall<()> {
		cx.call_host(&PostMessage {
			page: self.id,
			message,
		})
	}

	/// Changes the settings of the page that `config` gives.
	///
	/// # Errors
	///
	/// The call fails if `config` mutes or unmutes the page's audio and the `WebView` is too old to,
	/// as Android's `WebViewFeature.MUTE_AUDIO` tells. The settings that come before
	/// [`audio_muted`](WebPageConfig::audio_muted) in `config` are changed all the same.
	pub fn configure(self, cx: &App, config: &WebPageConfig<'_>) -> HostCall<()> {
		cx.call_host(&Configure {
			page: self.id,
			config,
		})
	}

	/// Makes the page light or dark as `theme` says, as [`configure`](Self::configure) does.
	pub fn set_theme(self, cx: &App, theme: PageTheme) -> HostCall<()> {
		self.configure(cx, &WebPageConfig {
			theme: Some(theme),
			..WebPageConfig::default()
		})
	}

	/// Sets what the page shows where it has drawn nothing, as [`configure`](Self::configure) does.
	pub fn set_background_color(self, cx: &App, color: impl Into<Hsla>) -> HostCall<()> {
		self.configure(cx, &WebPageConfig {
			background_color: Some(color.into()),
			..WebPageConfig::default()
		})
	}

	/// Runs `script` in the page's document, and returns the value of its last expression.
	///
	/// The value is `null` if the script gives `undefined`, does not parse or throws. A promise is not
	/// waited for, and gives `{}`. The `WebView` writes the value as JSON by rules of its own, under
	/// which a `Date` is a number of seconds. A script that needs those of `JSON.stringify` calls it
	/// itself, and its value is then that string.
	///
	/// The call is made at once, and dropping what this returns gives up its value, though the script
	/// may run all the same.
	///
	/// # Errors
	///
	/// Returns the error that the host failed the call with, such as when the page is closed before
	/// the script returns.
	pub fn evaluate_javascript(
		self, cx: &App, script: &str,
	) -> impl Future<Output = Result<Value, HostError>> + use<> {
		let json = cx.call_host(&EvaluateJavascript {
			page: self.id,
			script,
		});
		async move {
			serde_json::from_str(&json.await?).map_err(|error| HostError::Value(error.to_string()))
		}
	}
}

#[derive(Default)]
struct Pages {
	last: u64,
}

impl Global for Pages {}

#[derive(Serialize)]
struct PageArguments {
	page: u64,
}

#[derive(Serialize)]
struct Open<'a> {
	page: u64,
	#[serde(flatten)]
	options: &'a WebPageOptions<'a>,
}

impl HostStream for Open<'_> {
	type Item = PageEvent;

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.events";
}

#[derive(Serialize)]
struct Load<'a> {
	page: u64,
	#[serde(flatten)]
	request: LoadRequest<'a>,
}

impl HostMethod for Load<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.load";
}

#[derive(Serialize)]
struct Reload {
	page: u64,
}

impl HostMethod for Reload {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.reload";
}

#[derive(Serialize)]
struct Stop {
	page: u64,
}

impl HostMethod for Stop {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.stop";
}

#[derive(Serialize)]
struct GoBack {
	page: u64,
}

impl HostMethod for GoBack {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.go_back";
}

#[derive(Serialize)]
struct CanGoBack {
	page: u64,
}

impl HostMethod for CanGoBack {
	type Output = bool;

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.can_go_back";
}

#[derive(Serialize)]
struct GoForward {
	page: u64,
}

impl HostMethod for GoForward {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.go_forward";
}

#[derive(Serialize)]
struct CanGoForward {
	page: u64,
}

impl HostMethod for CanGoForward {
	type Output = bool;

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.can_go_forward";
}

#[derive(Serialize)]
struct PostMessage<'a> {
	page: u64,
	message: &'a str,
}

impl HostMethod for PostMessage<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.post_message";
}

#[derive(Serialize)]
struct Configure<'a> {
	page: u64,
	#[serde(flatten)]
	config: &'a WebPageConfig<'a>,
}

impl HostMethod for Configure<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.configure";
}

#[derive(Serialize)]
struct EvaluateJavascript<'a> {
	page: u64,
	script: &'a str,
}

impl HostMethod for EvaluateJavascript<'_> {
	type Output = String;

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.evaluate_javascript";
}
