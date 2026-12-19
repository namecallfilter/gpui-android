use std::fmt::{self, Debug, Formatter};

use gpui::App;
use gpui::android::{AppExt, HostCall, HostMethod};
use serde::{Deserialize, Serialize};

use crate::Redacted;

/// The cookies that the app's `WebView`s send with a request for a URL, as [`cookies`] reads them.
#[derive(Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "Option<String>")]
pub struct Cookies {
	header: String,
}

impl Cookies {
	/// The value of the first cookie called `name`.
	#[must_use]
	pub fn get(&self, name: &str) -> Option<&str> {
		self.iter()
			.find_map(|(cookie, value)| (cookie == name).then_some(value))
	}

	/// The name and the value of each cookie. The name of a cookie that has none is empty.
	pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
		self.header
			.split("; ")
			.filter(|cookie| !cookie.is_empty())
			.map(|cookie| cookie.split_once('=').unwrap_or(("", cookie)))
	}

	/// The value of the `Cookie` header that a request of the app's own sends them with, which is
	/// empty if there are none.
	#[must_use]
	pub fn header(&self) -> &str {
		&self.header
	}
}

impl From<Option<String>> for Cookies {
	fn from(header: Option<String>) -> Self {
		Self {
			header: header.unwrap_or_default(),
		}
	}
}

impl Debug for Cookies {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_tuple("Cookies").field(&Redacted).finish()
	}
}

/// Reads the cookies of `url`, with those that are `HttpOnly`, which no script of the page can read.
///
/// The app's `WebView`s share their cookies, and keep them when the app ends.
pub fn cookies(cx: &App, url: &str) -> HostCall<Cookies> {
	cx.call_host(&GetCookies { url })
}

/// Sets `cookie`, written as a `Set-Cookie` header is, such as `theme=dark; Path=/; Secure`, as if
/// the server of `url` had sent it. The call returns once the cookie is saved, and fails if the
/// `WebView` does not take it, as it does not take a `Secure` one from an `http:` URL.
pub fn set_cookie(cx: &App, url: &str, cookie: &str) -> HostCall<()> {
	cx.call_host(&SetCookie { url, cookie })
}

/// What [`clear_browsing_data`] clears of every site.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub struct BrowsingData {
	/// The cookies.
	pub cookies: bool,
	/// What pages keep in DOM storage, such as `localStorage`.
	pub dom_storage: bool,
	/// The cache of what pages loaded.
	pub cache: bool,
}

impl BrowsingData {
	/// All that the app's `WebView`s keep of a site.
	pub const ALL: Self = Self {
		cookies: true,
		dom_storage: true,
		cache: true,
	};
}

/// Clears what `data` says of what the app's `WebView`s keep of every site. The call returns once
/// the cookies are gone, from the disk as well, if it clears them.
///
/// The pages that are open stay as they are, and can set cookies again. A page whose
/// [`PageEvent`](crate::PageEvent) stream the app dropped before the call is closed before anything
/// is cleared.
pub fn clear_browsing_data(cx: &App, data: BrowsingData) -> HostCall<()> {
	cx.call_host(&ClearBrowsingData(data))
}

#[derive(Serialize)]
struct GetCookies<'a> {
	url: &'a str,
}

impl HostMethod for GetCookies<'_> {
	type Output = Cookies;

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.cookies";
}

#[derive(Serialize)]
struct SetCookie<'a> {
	url: &'a str,
	cookie: &'a str,
}

impl HostMethod for SetCookie<'_> {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.set_cookie";
}

#[derive(Serialize)]
struct ClearBrowsingData(BrowsingData);

impl HostMethod for ClearBrowsingData {
	type Output = ();

	const NAME: &'static str = "io.github.namecallfilter.gpui.webview.clear_browsing_data";
}
