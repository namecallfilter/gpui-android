//! Routes, the values that name an app's screens, and the deep links that open them.

use std::borrow::Cow;
use std::fmt;

use percent_encoding::percent_decode_str;

/// A value that names a screen of the app, of which a [`Navigator`](crate::Navigator) makes the
/// view.
///
/// A route names the route under it, so that a deep link to it opens a stack that back goes down
/// through, as Android's Navigation opens a deep link with the parents of its destination under it.
pub trait Route: Sized {
	/// The route under this one in the stack that a deep link to it opens, or `None` for a route at
	/// the bottom of a stack.
	fn parent(&self) -> Option<Self>;

	/// The stack that a deep link to this route opens: its parents, from the first, under it.
	fn stack(self) -> Vec<Self> {
		let mut stack = vec![self];
		while let Some(parent) = stack.last().and_then(Self::parent) {
			stack.push(parent);
		}
		stack.reverse();
		stack
	}
}

/// The deep links that open the app's routes, each a pattern of URLs with the function that makes a
/// route of a URL that matches it.
///
/// A pattern is a URL whose path segments may each be `{name}`, which matches any one segment. A
/// URL matches a pattern if it has the pattern's scheme and host, in any case, and as many path
/// segments, each of them the same as the pattern's or matched by a `{name}`. Empty segments, as a
/// slash at the end leaves, are left out, and so are the query and the fragment. A link's route is
/// that of the first pattern that it matches whose function makes one.
///
/// An app finds the route of the `data` of each [`Intent`](gpui::android::Intent) that opens it,
/// and sets its navigator's stack to the route's [`stack`](Route::stack). Any app can send a link,
/// so a route made of one is to be checked as anything else that the user types.
///
/// # Examples
///
/// ```
/// use gpui_android_components::{Links, Route};
///
/// #[derive(Debug, PartialEq)]
/// enum Mail {
/// 	Inbox,
/// 	Message(u32),
/// }
///
/// impl Route for Mail {
/// 	fn parent(&self) -> Option<Self> {
/// 		match self {
/// 			Self::Inbox => None,
/// 			Self::Message(_) => Some(Self::Inbox),
/// 		}
/// 	}
/// }
///
/// let links = Links::new()
/// 	.link("mail://inbox", |_| Some(Mail::Inbox))
/// 	.link("mail://inbox/{id}", |link| {
/// 		Some(Mail::Message(link.get("id")?.parse().ok()?))
/// 	});
/// assert_eq!(
/// 	links.route("mail://inbox/42").map(Route::stack),
/// 	Some(vec![Mail::Inbox, Mail::Message(42)])
/// );
/// assert_eq!(links.route("mail://inbox/new"), None);
/// ```
pub struct Links<R> {
	links: Vec<Link<R>>,
}

struct Link<R> {
	pattern: Url<'static>,
	route: RouteOf<R>,
}

type RouteOf<R> = Box<dyn Fn(&LinkParams<'_>) -> Option<R>>;

impl<R> fmt::Debug for Links<R> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_list()
			.entries(self.links.iter().map(|link| &link.pattern))
			.finish()
	}
}

impl<R> Default for Links<R> {
	fn default() -> Self {
		Self::new()
	}
}

impl<R> Links<R> {
	/// Links that open no route.
	#[must_use]
	pub const fn new() -> Self {
		Self { links: Vec::new() }
	}

	/// Has a URL that matches `pattern` open the route that `route` makes of its segments and its
	/// query, if it makes one.
	///
	/// # Panics
	///
	/// Panics if `pattern` has no scheme.
	#[must_use]
	pub fn link(
		mut self, pattern: &'static str, route: impl Fn(&LinkParams<'_>) -> Option<R> + 'static,
	) -> Self {
		let pattern = Url::parse(pattern).unwrap_or_else(|| {
			panic!(
				"a pattern is a URL with a scheme, as `app://host/path` is, where {pattern:?} is not"
			)
		});
		self.links.push(Link {
			pattern,
			route: Box::new(route),
		});
		self
	}

	/// The route that `url` opens, or `None` if it matches no pattern whose function makes one of it.
	#[must_use]
	pub fn route(&self, url: &str) -> Option<R> {
		let url = Url::parse(url)?;
		self.links
			.iter()
			.find_map(|link| (link.route)(&link.pattern.params(&url)?))
	}
}

/// What a link has in the segments that the `{name}`s of the pattern that it matched match, and in
/// its query.
#[derive(Debug, Clone)]
pub struct LinkParams<'a> {
	/// The names of the pattern's `{name}`s, each with the segment of the link that it matched.
	segments: Vec<(&'a str, &'a str)>,
	query: &'a str,
}

impl<'a> LinkParams<'a> {
	/// The segment that `{name}` matched, or else the value of the query's parameter `name`,
	/// percent-decoded, or `None` if there is neither or it is not UTF-8.
	#[must_use]
	pub fn get(&self, name: &str) -> Option<Cow<'a, str>> {
		let segment = self
			.segments
			.iter()
			.find_map(|&(param, segment)| (param == name).then_some(segment));
		let value = segment.or_else(|| {
			self.query.split('&').find_map(|pair| {
				let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
				(key == name).then_some(value)
			})
		})?;
		percent_decode_str(value).decode_utf8().ok()
	}
}

#[derive(Debug)]
struct Url<'a> {
	scheme: &'a str,
	host: &'a str,
	/// The path's segments, without the empty ones.
	segments: Vec<&'a str>,
	query: &'a str,
}

impl<'a> Url<'a> {
	fn parse(url: &'a str) -> Option<Self> {
		let url = url.split_once('#').map_or(url, |(url, _)| url);
		let (url, query) = url.split_once('?').unwrap_or((url, ""));
		let (scheme, rest) = url.split_once("://")?;
		let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
		Some(Self {
			scheme,
			host,
			segments: path
				.split('/')
				.filter(|segment| !segment.is_empty())
				.collect(),
			query,
		})
	}

	/// What `url` has in this pattern's `{name}`s and in its query, or `None` if it does not match
	/// the pattern.
	fn params(&self, url: &Url<'a>) -> Option<LinkParams<'a>> {
		if !self.scheme.eq_ignore_ascii_case(url.scheme)
			|| !self.host.eq_ignore_ascii_case(url.host)
			|| self.segments.len() != url.segments.len()
		{
			return None;
		}
		let mut segments = Vec::new();
		for (&pattern, &segment) in self.segments.iter().zip(&url.segments) {
			match pattern
				.strip_prefix('{')
				.and_then(|pattern| pattern.strip_suffix('}'))
			{
				Some(name) => segments.push((name, segment)),
				None if pattern == segment => {}
				None => return None,
			}
		}
		Some(LinkParams {
			segments,
			query: url.query,
		})
	}
}
