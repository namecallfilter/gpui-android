//! Web pages in Android `WebView`s.
//!
//! This is a gpui-android plugin, as [`plugins/README.md`](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
//! describes: a Rust crate that an app depends on, and the Android library in the repository's
//! [`plugins/webview/android`](https://github.com/namecallfilter/gpui-android/tree/master/plugins/webview/android),
//! which the app's Android build depends on and which registers its views, methods and stream as
//! the app's library loads.
//!
//! [`web_view`] is an element that shows the page at a URL. A [`WebPage`] is a page that the app
//! controls and hears from, and that lives on while no element shows it, such as the login of an
//! OAuth service:
//!
//! ```
//! use gpui::android::HostItems;
//! use gpui::{App, AppContext, Styled, Task, px};
//! use gpui_android_webview::{PageEvent, UrlRule, WebPage, WebPageOptions};
//!
//! /// Opens the service's login page, which is sent to the app's own URL once the user has logged in.
//! fn log_in(cx: &mut App) -> (WebPage, Task<Option<String>>) {
//! 	let (page, mut events) = WebPage::open(cx, &WebPageOptions {
//! 		url: "https://login.example.com/authorize?client_id=app",
//! 		block_urls: &[UrlRule::Endpoint("https://app.example.com/callback")],
//! 		..WebPageOptions::default()
//! 	});
//! 	let _view = page.view().w(px(320.)).h(px(480.));
//! 	let callback = cx.spawn(async move |_cx| {
//! 		while let Some(event) = events.next().await {
//! 			if let Ok(PageEvent::NavigationBlocked {
//! 				url,
//! 				main_frame: true,
//! 			}) = event
//! 			{
//! 				return Some(url);
//! 			}
//! 		}
//! 		None
//! 	});
//! 	(page, callback)
//! }
//! ```
//!
//! What a page's URLs, headers, cookies and scripts hold can be secret, so the `Debug` of this
//! crate's types leaves them out, and so do the errors and the log of its Android library.

mod browsing_data;
mod event;
mod page;

use std::fmt::{self, Debug, Formatter};

use gpui::android::{NativeView, native_view};
use serde::Serialize;

pub use crate::browsing_data::{BrowsingData, Cookies, clear_browsing_data, cookies, set_cookie};
pub use crate::event::{ConsoleLevel, PageEvent};
pub use crate::page::{
	HeadlessOptions, LoadRequest, PageTheme, UrlRule, WebPage, WebPageConfig, WebPageOptions,
};

/// The name that the plugin's Android library registers the factory of the view of a [`web_view`]
/// as.
pub const NATIVE_VIEW: &str = "io.github.namecallfilter.gpui.webview";

#[derive(Serialize)]
struct Arguments<'a> {
	url: &'a str,
}

/// An element that shows the page at `url` in an Android `WebView`, which loads it again each
/// time the element is given another URL. The page's links open in the view, and the view runs
/// the page's JavaScript.
///
/// The element is as large as its style makes it, and its style gives it a height: a `WebView`
/// that the layout asks how high it is measures the page it has loaded so far.
///
/// # Examples
///
/// ```
/// use gpui::{Styled, px};
/// use gpui_android_webview::web_view;
///
/// let page = web_view("https://www.gpui.rs").w_full().h(px(480.));
/// ```
#[must_use]
pub fn web_view(url: &str) -> NativeView {
	native_view(NATIVE_VIEW).arguments(&Arguments { url })
}

/// Stands in a type's `Debug` for what may be secret.
struct Redacted;

impl Debug for Redacted {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str("[redacted]")
	}
}
