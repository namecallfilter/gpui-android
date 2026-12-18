//! A link opens the route of the first pattern that it matches whose function makes one, and a
//! route opens a stack of its parents under it.

use gpui_android_components::{Links, Route};

#[derive(Debug, Clone, PartialEq)]
enum Mail {
	Inbox,
	Message(u32),
	Reply(u32),
	Search(String),
}

impl Route for Mail {
	fn parent(&self) -> Option<Self> {
		match self {
			Self::Inbox | Self::Search(_) => None,
			Self::Message(_) => Some(Self::Inbox),
			&Self::Reply(id) => Some(Self::Message(id)),
		}
	}
}

fn links() -> Links<Mail> {
	Links::new()
		.link("mail://inbox", |_| Some(Mail::Inbox))
		.link("mail://inbox/{id}", |link| {
			Some(Mail::Message(link.get("id")?.parse().ok()?))
		})
		.link("mail://inbox/{id}/reply", |link| {
			Some(Mail::Reply(link.get("id")?.parse().ok()?))
		})
		.link("mail://inbox/{query}", |link| {
			Some(Mail::Search(link.get("query")?.into_owned()))
		})
		.link("https://mail.example/search", |link| {
			Some(Mail::Search(link.get("q")?.into_owned()))
		})
}

#[test]
fn a_link_opens_the_route_of_the_pattern_whose_segments_it_has() {
	let links = links();
	assert_eq!(links.route("mail://inbox"), Some(Mail::Inbox));
	assert_eq!(links.route("mail://inbox/42"), Some(Mail::Message(42)));
	assert_eq!(links.route("mail://inbox/42/reply"), Some(Mail::Reply(42)));
	assert_eq!(links.route("mail://inbox/42/forward"), None);
	assert_eq!(links.route("mail://outbox/42"), None);
	assert_eq!(links.route("post://inbox/42"), None);
	assert_eq!(links.route("inbox/42"), None);
}

#[test]
fn a_link_whose_first_pattern_makes_no_route_opens_that_of_the_next() {
	assert_eq!(
		links().route("mail://inbox/news"),
		Some(Mail::Search("news".to_owned()))
	);
}

#[test]
fn the_scheme_and_host_match_in_any_case_and_empty_segments_the_query_and_the_fragment_are_left_out()
 {
	let links = links();
	assert_eq!(links.route("MAIL://Inbox/42/"), Some(Mail::Message(42)));
	assert_eq!(links.route("mail://inbox//42"), Some(Mail::Message(42)));
	assert_eq!(
		links.route("mail://inbox/42?from=push#top"),
		Some(Mail::Message(42))
	);
	assert_eq!(links.route("mail://inbox/"), Some(Mail::Inbox));
}

#[test]
fn a_link_has_its_segments_and_its_query_parameters_percent_decoded() {
	let links = links();
	assert_eq!(
		links.route("mail://inbox/caf%C3%A9"),
		Some(Mail::Search("café".to_owned()))
	);
	assert_eq!(
		links.route("https://mail.example/search?page=2&q=two%20words#results"),
		Some(Mail::Search("two words".to_owned()))
	);
	assert_eq!(links.route("https://mail.example/search?page=2"), None);
	assert_eq!(links.route("mail://inbox/%FF"), None);
}

#[test]
fn a_route_opens_the_stack_of_its_parents_under_it() {
	assert_eq!(Mail::Reply(7).stack(), [
		Mail::Inbox,
		Mail::Message(7),
		Mail::Reply(7)
	]);
	assert_eq!(Mail::Inbox.stack(), [Mail::Inbox]);
}

#[test]
#[should_panic(expected = "a pattern is a URL with a scheme")]
fn a_pattern_without_a_scheme_is_refused() {
	let _ = Links::<Mail>::new().link("inbox/{id}", |_| Some(Mail::Inbox));
}
