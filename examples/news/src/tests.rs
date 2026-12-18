use std::collections::HashMap;
use std::iter;

use gpui::android::{Environment, HostEvent, HostRequest, NodeId, Role, TestApp};
use gpui::material_symbols::MaterialSymbols;
use gpui::{px, size};
use gpui_android_wire::{Batch, NodeKind, Op, Prop, PropChange, PropId};

use crate::article::articles;
use crate::library::SAVED;

const PHONE: (f32, f32) = (412., 915.);
const TABLET: (f32, f32) = (1280., 800.);

struct View {
	kind: NodeKind,
	children: Vec<NodeId>,
	rows: Vec<Option<NodeId>>,
	text: Option<String>,
	label: Option<String>,
	role: Option<Role>,
	selected: bool,
	tag: Option<String>,
}

struct Host {
	app: TestApp,
	views: HashMap<NodeId, View>,
	root: Option<NodeId>,
	written: Vec<Option<String>>,
}

impl Host {
	fn open((width, height): (f32, f32), stored: Option<&str>) -> Self {
		let mut app = TestApp::with_assets(MaterialSymbols);
		app.environment_changed(Environment {
			viewport_size: size(px(width), px(height)),
			..Environment::default()
		});
		app.window_active(true);
		app.update(crate::open).unwrap();
		let read = app
			.take_host_requests()
			.into_iter()
			.find_map(|request| match request {
				HostRequest::Call {
					request,
					name: "gpui.read_preference",
					arguments,
				} => {
					assert_eq!(arguments, format!(r#"{{"key":"{SAVED}"}}"#));
					Some(request)
				}
				_ => None,
			})
			.expect("the app reads the saved stories as it starts");
		app.send(HostEvent::Reply {
			request: read,
			value: serde_json::to_string(&stored).unwrap(),
		});
		let mut host = Self {
			app,
			views: HashMap::new(),
			root: None,
			written: Vec::new(),
		};
		host.sync();
		host
	}

	fn sync(&mut self) {
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).unwrap();
			for op in batch.ops() {
				self.apply(op);
			}
		}
		for request in self.app.take_host_requests() {
			if let HostRequest::Call {
				name: "gpui.write_preference",
				arguments,
				..
			} = request
			{
				let arguments: serde_json::Value = serde_json::from_str(&arguments).unwrap();
				assert_eq!(arguments["key"], SAVED);
				self.written
					.push(arguments["value"].as_str().map(str::to_owned));
			}
		}
	}

	fn apply(&mut self, op: Op<'_>) {
		match op {
			Op::Create { node, kind } => {
				let view = View {
					kind,
					children: Vec::new(),
					rows: Vec::new(),
					text: None,
					label: None,
					role: None,
					selected: false,
					tag: None,
				};
				self.views.insert(node, view);
			}
			Op::Delete { node } => {
				self.views.remove(&node);
			}
			Op::SetRoot { node } => self.root = Some(node),
			Op::SetChildren { node, children } => self.view(node).children = children.collect(),
			Op::SetProps { node, props } => {
				let view = self.view(node);
				for change in props {
					match change {
						PropChange::Set(Prop::Text(text)) => view.text = Some(text.to_owned()),
						PropChange::Set(Prop::AccessibilityLabel(label)) => {
							view.label = Some(label.to_owned());
						}
						PropChange::Set(Prop::AccessibilityRole(role)) => view.role = role,
						PropChange::Set(Prop::Selected(selected)) => {
							view.selected = selected == Some(true);
						}
						PropChange::Set(Prop::TestTag(tag)) => view.tag = Some(tag.to_owned()),
						PropChange::Reset(PropId::Text) => view.text = None,
						PropChange::Reset(PropId::AccessibilityLabel) => view.label = None,
						PropChange::Reset(PropId::AccessibilityRole) => view.role = None,
						PropChange::Reset(PropId::Selected) => view.selected = false,
						PropChange::Reset(PropId::TestTag) => view.tag = None,
						_ => {}
					}
				}
			}
			Op::ListSplice {
				node,
				start,
				removed,
				inserted,
				..
			} => {
				let view = self.view(node);
				let start = usize::try_from(start).unwrap();
				let end = start + usize::try_from(removed).unwrap();
				let inserted = iter::repeat_n(None, usize::try_from(inserted).unwrap());
				view.rows.splice(start..end, inserted);
			}
			Op::ListRows { node, start, rows } => {
				let view = self.view(node);
				for (at, row) in (usize::try_from(start).unwrap()..).zip(rows) {
					view.rows[at] = Some(row);
				}
			}
			_ => {}
		}
	}

	fn view(&mut self, node: NodeId) -> &mut View {
		self.views.get_mut(&node).unwrap()
	}

	fn under(&self, node: NodeId) -> Vec<NodeId> {
		let mut nodes = vec![node];
		let view = &self.views[&node];
		for &child in view.children.iter().chain(view.rows.iter().flatten()) {
			nodes.extend(self.under(child));
		}
		nodes
	}

	fn root(&self) -> NodeId {
		self.root.unwrap()
	}

	fn shown(&self) -> Vec<NodeId> {
		self.under(self.root())
	}

	fn texts_under(&self, node: NodeId) -> Vec<&str> {
		let texts = self.under(node).into_iter();
		texts
			.filter_map(|node| self.views[&node].text.as_deref())
			.collect()
	}

	fn texts(&self) -> Vec<&str> {
		self.texts_under(self.root())
	}

	fn results(&self) -> Vec<&str> {
		let texts = self.texts_under(self.tag("search")).into_iter();
		texts
			.filter(|&text| articles().iter().any(|article| article.title == text))
			.collect()
	}

	fn stories(&self, within: NodeId) -> Vec<&str> {
		let nodes = self.under(within).into_iter();
		nodes
			.filter_map(|node| self.views[&node].tag.as_deref()?.strip_prefix("story-"))
			.collect()
	}

	fn page(&self, name: &str) -> NodeId {
		self.tag(&format!("page-{name}"))
	}

	fn row(&self, within: NodeId, slug: &str) -> NodeId {
		self.tagged(within, &format!("story-{slug}"))
	}

	fn selected(&self) -> Vec<String> {
		let nodes = self.shown().into_iter();
		nodes
			.filter(|node| {
				let view = &self.views[node];
				view.role == Some(Role::Tab) && view.selected
			})
			.map(|node| self.texts_under(node).concat())
			.collect()
	}

	fn tab(&self, name: &str) -> NodeId {
		let nodes = self.shown().into_iter();
		nodes
			.filter(|node| self.views[node].role == Some(Role::Tab))
			.find(|&node| self.texts_under(node) == [name])
			.unwrap_or_else(|| panic!("a tab is named {name}"))
	}

	fn tagged(&self, within: NodeId, tag: &str) -> NodeId {
		self.only(within, |view| view.tag.as_deref() == Some(tag))
	}

	fn tag(&self, tag: &str) -> NodeId {
		self.tagged(self.root(), tag)
	}

	fn has_tag(&self, tag: &str) -> bool {
		self.shown()
			.into_iter()
			.any(|node| self.views[&node].tag.as_deref() == Some(tag))
	}

	fn labelled(&self, within: NodeId, label: &str) -> NodeId {
		self.only(within, |view| view.label.as_deref() == Some(label))
	}

	fn only(&self, within: NodeId, matches: impl Fn(&View) -> bool) -> NodeId {
		let mut found = self
			.under(within)
			.into_iter()
			.filter(|node| matches(&self.views[node]));
		let node = found.next().expect("a node matches");
		assert!(found.next().is_none(), "one node matches");
		node
	}

	fn click(&mut self, node: NodeId) {
		self.app.click(node);
		self.sync();
	}

	fn back(&mut self) {
		let reading = self.tag("reading");
		self.app.back(reading, false);
		self.sync();
	}

	fn search(&mut self, revision: u32, text: &str) {
		let field = self.only(self.root(), |view| view.kind == NodeKind::TextInput);
		if revision == 1 {
			self.app.focus_changed(Some(field));
			self.sync();
		}
		self.app.edit_text(field, revision, text);
		self.sync();
	}
}

#[test]
fn a_topic_shows_the_feed_at_its_page() {
	let mut host = Host::open(PHONE, None);
	assert_eq!(host.selected(), ["Top Stories", "For You"]);

	host.click(host.tab("Design"));
	assert_eq!(host.selected(), ["Design", "For You"]);

	host.click(host.tab("Topics"));
	assert_eq!(host.selected(), ["Topics"]);

	host.click(host.tag("topic-Science"));
	assert_eq!(host.selected(), ["Science", "For You"]);
	assert_eq!(host.stories(host.page("Science")), [
		"kelp-forests",
		"backyard-astronomers",
		"glacier-sounds"
	]);
}

#[test]
fn search_lists_the_stories_that_match_what_is_typed() {
	let mut host = Host::open(PHONE, None);
	assert_eq!(host.results(), [] as [&str; 0]);

	host.search(1, "glacier");
	assert_eq!(host.results(), ["Listening to a glacier melt"]);

	host.search(2, "Design");
	assert_eq!(host.results(), [
		"The return of the serif",
		"Why the best apps still work without a signal",
		"What color is your city?",
		"A short history of the chair you are sitting on",
		"Designing interfaces that know when to be quiet",
	]);

	host.search(3, "volcano");
	assert_eq!(host.results(), [] as [&str; 0]);
	assert!(
		host.texts_under(host.tag("search"))
			.contains(&"No stories match")
	);
}

#[test]
fn the_bookmark_saves_a_story_in_the_preferences_and_on_the_saved_screen() {
	let mut host = Host::open(PHONE, None);
	let row = host.row(host.page("Top Stories"), "serif-revival");
	host.click(host.labelled(row, "Save for later"));
	assert_eq!(host.written, [Some("serif-revival".to_owned())]);
	assert!(
		!host.has_tag("headline"),
		"the bookmark does not open the story"
	);
	assert!(host.texts().contains(&"Saved for later"));
	host.labelled(row, "Remove from saved");

	host.click(host.tab("Saved"));
	assert_eq!(host.stories(host.root()), ["serif-revival"]);

	let row = host.row(host.root(), "serif-revival");
	host.click(host.labelled(row, "Remove from saved"));
	assert_eq!(host.written.last(), Some(&Some(String::new())));
	assert_eq!(host.stories(host.root()), [] as [&str; 0]);
	assert!(host.texts().contains(&"Nothing saved yet"));
}

#[test]
fn the_saved_screen_lists_the_stories_saved_before_that_the_app_has() {
	let mut host = Host::open(PHONE, Some("kelp-forests\nretired-story\nglacier-sounds"));
	host.click(host.tab("Saved"));
	assert_eq!(host.stories(host.root()), [
		"kelp-forests",
		"glacier-sounds"
	]);
}

#[test]
fn a_story_opens_over_the_feed_until_back() {
	let mut host = Host::open(PHONE, None);
	host.click(host.row(host.page("Top Stories"), "kelp-forests"));
	assert_eq!(host.texts_under(host.tag("headline")), [
		"The kelp forests are coming back"
	]);

	host.click(host.row(host.tag("reading"), "glacier-sounds"));
	assert_eq!(host.texts_under(host.tag("headline")), [
		"Listening to a glacier melt"
	]);

	host.back();
	assert!(!host.has_tag("reading"));
	assert_eq!(host.selected(), ["Top Stories", "For You"]);
}

#[test]
fn a_wide_window_shows_the_story_beside_the_list() {
	let mut host = Host::open(TABLET, None);
	assert!(host.texts().contains(&"Pick a story"));

	host.click(host.row(host.page("Top Stories"), "kelp-forests"));
	assert_eq!(host.texts_under(host.tag("headline")), [
		"The kelp forests are coming back"
	]);
	assert!(!host.texts().contains(&"Pick a story"));

	host.click(host.row(host.page("Top Stories"), "offline-first"));
	assert_eq!(host.texts_under(host.tag("headline")), [
		"Why the best apps still work without a signal"
	]);
}
