use std::collections::BTreeMap;
use std::fmt::{self, Debug, Formatter};

use serde::Deserialize;

use crate::Redacted;

/// What a [`WebPage`](crate::WebPage) tells the app, in the order in which Android tells of it.
///
/// Its URLs are whole, with their query and fragment.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
#[non_exhaustive]
pub enum PageEvent {
	/// A link, a script or a redirect takes the page to `url`. Android does not ask about a URL
	/// that the app itself loads, a form that is sent with `POST` or a move within the document,
	/// which [`Started`](Self::Started) and [`Visited`](Self::Visited) tell of.
	Navigating { url: String },
	/// A rule of [`block_urls`](crate::WebPageOptions::block_urls) kept the page from going to
	/// `url`, and the page stays where it was.
	///
	/// If not `main_frame`, what was kept from it is a frame within the page, which may hold another
	/// site's document. Its `url` is never `http:` or `https:`, as Android does not ask about those.
	NavigationBlocked { url: String, main_frame: bool },
	/// The page started to load the document at `url`.
	Started { url: String },
	/// The page's URL became `url`, be it another document or a move within the one it has, such as
	/// to a fragment or with `history.pushState`. `can_go_back` is what
	/// [`WebPage::can_go_back`](crate::WebPage::can_go_back) answered then.
	Visited { url: String, can_go_back: bool },
	/// The page finished loading the document at `url`, which may be the one that
	/// [`Failed`](Self::Failed).
	Finished { url: String },
	/// The document at `url` was not loaded, for the reason that `code`, one of Android's
	/// `WebViewClient.ERROR_*`, and `description` give.
	Failed {
		url: String,
		code: i32,
		description: String,
	},
	/// The server answered for the document at `url` with the error `status`, from 400 up. The page
	/// shows what came with it. This usually comes before the document's [`Started`](Self::Started).
	HttpError { url: String, status: u16 },
	/// The page asked for `url`, which matches a rule of
	/// [`observe_requests`](crate::WebPageOptions::observe_requests), as one of its documents, for
	/// something in them or from a script.
	///
	/// `headers` are those that the page gave the request. Android leaves out what it adds itself,
	/// such as the cookies.
	Requested {
		url: String,
		method: String,
		headers: BTreeMap<String, String>,
	},
	/// A script of a document of `origin`, which one of
	/// [`script_origins`](crate::WebPageOptions::script_origins) matches, posted the app `data` with
	/// `gpui.postMessage`. If not `main_frame`, the document is in a frame within the page. What a
	/// script posts that is not a string, such as an `ArrayBuffer`, is not told of.
	Message {
		data: String,
		origin: String,
		main_frame: bool,
	},
	/// The page's document has the title `title`.
	TitleChanged { title: String },
	/// The page has loaded `progress` percent of its document.
	ProgressChanged { progress: u8 },
	/// A script of the page wrote `message` to its console at `line` of `source`, as
	/// [`console_messages`](crate::WebPageOptions::console_messages) asks.
	ConsoleMessage {
		level: ConsoleLevel,
		message: String,
		source: String,
		line: u32,
	},
	/// The process that renders the page is gone: it crashed, or else Android took back its memory.
	/// This is the last event, and the page is closed. The app opens another to show it again.
	///
	/// The `WebView`s of an app share that process, and Android ends the app with it if one of them
	/// is that of a [`web_view`](crate::web_view) element in a window.
	RendererGone { crashed: bool },
}

impl Debug for PageEvent {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Navigating { url: _ } => f
				.debug_struct("Navigating")
				.field("url", &Redacted)
				.finish(),
			Self::NavigationBlocked { url: _, main_frame } => f
				.debug_struct("NavigationBlocked")
				.field("url", &Redacted)
				.field("main_frame", main_frame)
				.finish(),
			Self::Started { url: _ } => f.debug_struct("Started").field("url", &Redacted).finish(),
			Self::Visited {
				url: _,
				can_go_back,
			} => f
				.debug_struct("Visited")
				.field("url", &Redacted)
				.field("can_go_back", can_go_back)
				.finish(),
			Self::Finished { url: _ } => {
				f.debug_struct("Finished").field("url", &Redacted).finish()
			}
			Self::Failed {
				url: _,
				code,
				description,
			} => f
				.debug_struct("Failed")
				.field("url", &Redacted)
				.field("code", code)
				.field("description", description)
				.finish(),
			Self::HttpError { url: _, status } => f
				.debug_struct("HttpError")
				.field("url", &Redacted)
				.field("status", status)
				.finish(),
			Self::Requested {
				url: _,
				method,
				headers: _,
			} => f
				.debug_struct("Requested")
				.field("url", &Redacted)
				.field("method", method)
				.field("headers", &Redacted)
				.finish(),
			Self::Message {
				data: _,
				origin,
				main_frame,
			} => f
				.debug_struct("Message")
				.field("data", &Redacted)
				.field("origin", origin)
				.field("main_frame", main_frame)
				.finish(),
			Self::TitleChanged { title: _ } => f
				.debug_struct("TitleChanged")
				.field("title", &Redacted)
				.finish(),
			Self::ProgressChanged { progress } => f
				.debug_struct("ProgressChanged")
				.field("progress", progress)
				.finish(),
			Self::ConsoleMessage {
				level,
				message: _,
				source: _,
				line,
			} => f
				.debug_struct("ConsoleMessage")
				.field("level", level)
				.field("message", &Redacted)
				.field("source", &Redacted)
				.field("line", line)
				.finish(),
			Self::RendererGone { crashed } => f
				.debug_struct("RendererGone")
				.field("crashed", crashed)
				.finish(),
		}
	}
}

/// How much a [`PageEvent::ConsoleMessage`] matters, as the method of `console` that wrote it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ConsoleLevel {
	Tip,
	Log,
	Warning,
	Error,
	Debug,
}
