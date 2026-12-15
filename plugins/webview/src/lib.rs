//! A web page in an Android `WebView`.
//!
//! This is a gpui-native plugin, as [`plugins/README.md`](https://github.com/namecallfilter/gpui-native/blob/master/plugins/README.md)
//! describes: a Rust crate that an app depends on, and the Android library in the repository's
//! [`plugins/webview/android`](https://github.com/namecallfilter/gpui-native/tree/master/plugins/webview/android),
//! which the app's Android build depends on and which registers the factory of the view as the
//! app's library loads.

use gpui::native::{NativeView, native_view};
use serde::Serialize;

/// The name that the plugin's Android library registers the factory of the view as.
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
/// use gpui_native_webview::web_view;
///
/// let page = web_view("https://www.gpui.rs").w_full().h(px(480.));
/// ```
#[must_use]
pub fn web_view(url: &str) -> NativeView {
	native_view(NATIVE_VIEW).arguments(&Arguments { url })
}
