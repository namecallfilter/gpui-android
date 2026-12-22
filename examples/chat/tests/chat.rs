use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::iter;
use std::ops::Range;

use gpui::android::{HostEvent, HostRequest, NodeId, RequestId, TestApp};
use gpui_android_wire::{Batch, LongPress, Op, Prop, PropChange};

struct Chat {
	app: TestApp,
	intents: RequestId,
	parents: HashMap<NodeId, NodeId>,
	texts: HashMap<NodeId, String>,
	labels: HashMap<NodeId, String>,
	clickable: HashSet<NodeId>,
	long_pressable: HashSet<NodeId>,
	bold: HashMap<NodeId, Vec<Range<u32>>>,
	revisions: HashMap<NodeId, u32>,
	// Last spliced list: (node, version, row count).
	list: Option<(NodeId, u32, u32)>,
}

impl Chat {
	fn open() -> Self {
		let mut app = TestApp::new();
		app.update(chat::open).expect("the app has no window yet");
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
			.expect("the app follows the links that open it");
		Self {
			app,
			intents,
			parents: HashMap::new(),
			texts: HashMap::new(),
			labels: HashMap::new(),
			clickable: HashSet::new(),
			long_pressable: HashSet::new(),
			bold: HashMap::new(),
			revisions: HashMap::new(),
			list: None,
		}
	}

	fn shown(&mut self) -> Vec<String> {
		let mut shown = Vec::new();
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				match op {
					Op::SetProps { node, props } => {
						for change in props {
							let PropChange::Set(prop) = change else {
								continue;
							};
							match prop {
								Prop::Text(text) => {
									shown.push(text.to_owned());
									self.texts.insert(node, text.to_owned());
								}
								Prop::AccessibilityLabel(label) => {
									self.labels.insert(node, label.to_owned());
								}
								Prop::Clickable(true) => {
									self.clickable.insert(node);
								}
								Prop::LongPressable(LongPress::Own | LongPress::Around) => {
									self.long_pressable.insert(node);
								}
								Prop::TextRuns(runs) => {
									let bold = runs.iter().filter(|run| run.font_weight.is_some());
									self.bold
										.insert(node, bold.map(|run| run.start..run.end).collect());
								}
								_ => {}
							}
						}
					}
					Op::SetChildren { node, children } => {
						for child in children {
							self.parents.insert(child, node);
						}
					}
					Op::ListSplice {
						node,
						version,
						removed,
						inserted,
						..
					} => {
						let rows = match self.list {
							Some((list, _, rows)) if list == node => rows,
							_ => 0,
						};
						self.list = Some((node, version, rows - removed + inserted));
					}
					Op::ListRows { node, rows, .. } => {
						for row in rows {
							self.parents.insert(row, node);
						}
					}
					_ => {}
				}
			}
		}
		shown
	}

	fn rows(&mut self) -> Vec<String> {
		let (list, version, rows) = self.list.expect("a thread is open");
		self.app.list_range(list, version, 0..rows);
		self.shown()
	}

	fn showing(&self, text: &str) -> Vec<NodeId> {
		let mut nodes: Vec<NodeId> = self
			.texts
			.iter()
			.filter(|(_, shown)| *shown == text)
			.map(|(node, _)| *node)
			.collect();
		nodes.sort_by_key(|node| Reverse(node.0));
		nodes
	}

	fn ancestry(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
		iter::successors(Some(node), |node| self.parents.get(node).copied())
	}

	fn tap_target(&self, text: &str) -> NodeId {
		self.showing(text)
			.into_iter()
			.find_map(|node| {
				self.ancestry(node)
					.find(|node| self.clickable.contains(node))
			})
			.unwrap_or_else(|| panic!("nothing showing {text:?} is clickable"))
	}

	fn tap(&mut self, text: &str) {
		let target = self.tap_target(text);
		self.app.click(target);
	}

	fn press(&mut self, label: &str) {
		let button = self
			.labels
			.iter()
			.filter(|(node, shown)| *shown == label && self.clickable.contains(node))
			.map(|(node, _)| *node)
			.max_by_key(|node| node.0)
			.unwrap_or_else(|| panic!("no button reads {label:?}"));
		self.app.click(button);
	}

	fn long_press(&mut self, text: &str) {
		let target = self
			.showing(text)
			.into_iter()
			.find_map(|node| {
				self.ancestry(node)
					.find(|node| self.long_pressable.contains(node))
			})
			.unwrap_or_else(|| panic!("nothing showing {text:?} takes a long press"));
		self.app.long_press(target, 0., 0.);
	}

	fn type_in(&mut self, tag: &str, text: &str) -> NodeId {
		let input = self
			.app
			.find_tag(tag)
			.unwrap_or_else(|| panic!("an input is tagged {tag:?}"));
		let revision = self.revisions.entry(input).or_default();
		*revision += 1;
		let revision = *revision;
		self.app.edit_text(input, revision, text);
		input
	}

	fn follow(&mut self, link: &str) {
		self.app.send(HostEvent::StreamItem {
			request: self.intents,
			value: format!(r#"{{"action":"android.intent.action.VIEW","data":"{link}"}}"#),
		});
	}
}

#[test]
fn the_inbox_lists_the_latest_conversation_first_and_a_tap_opens_it() {
	let mut chat = Chat::open();
	let titles = [
		"Weekend hike",
		"Priya Raman",
		"Maya Chen",
		"Leo Martins",
		"Sam Okafor",
		"Elena Rossi",
		"Jonas Weber",
	];
	let listed: Vec<String> = chat
		.shown()
		.into_iter()
		.filter(|text| titles.contains(&text.as_str()))
		.collect();
	assert_eq!(
		listed, titles,
		"the conversations are in the order of their last messages"
	);

	chat.tap("Maya Chen");
	chat.shown();
	let shown = chat.rows();
	for text in [
		"Today",
		"Coffee at Ritual before work? I'll tell you my theory ☕",
	] {
		assert!(
			shown.iter().any(|shown| shown == text),
			"the thread shows {text:?}"
		);
	}
}

#[test]
fn a_link_opens_its_conversation_over_the_inbox() {
	let mut chat = Chat::open();
	chat.shown();
	chat.follow("gpui-chat://conversation/1");
	let mut shown = chat.shown();
	shown.extend(chat.rows());
	for text in ["Weekend hike", "Maya, Leo, Priya", "See you all Saturday!"] {
		assert!(
			shown.iter().any(|shown| shown == text),
			"the thread shows {text:?}"
		);
	}

	chat.follow("gpui-chat://conversation/99");
	assert_eq!(
		chat.shown(),
		[""; 0],
		"a link to no conversation opens nothing"
	);
}

#[test]
fn the_composer_highlights_mentions_suggests_people_and_sends() {
	let mut chat = Chat::open();
	chat.shown();
	chat.follow("gpui-chat://conversation/1");
	chat.shown();
	chat.rows();

	let composer = chat.type_in("composer", "Thanks @Pr");
	let shown = chat.shown();
	assert!(
		shown.iter().any(|shown| shown == "Priya Raman"),
		"the mention being typed suggests Priya, not {shown:?}"
	);
	assert!(
		!shown.iter().any(|shown| shown == "Leo Martins"),
		"the mention being typed suggests only the people it may be"
	);

	chat.type_in("composer", "@leo bring the stove, @Maya the map");
	chat.shown();
	assert_eq!(
		chat.bold[&composer],
		[0..4, 22..27],
		"the composer highlights both mentions"
	);

	chat.press("Send");
	let mut shown = chat.shown();
	shown.extend(chat.rows());
	assert!(
		shown
			.iter()
			.any(|shown| shown == "@leo bring the stove, @Maya the map"),
		"the thread shows the message that was sent, not {shown:?}"
	);
	let bubble = chat.showing("@leo bring the stove, @Maya the map")[0];
	assert_eq!(
		chat.bold[&bubble],
		[0..4, 22..27],
		"the bubble highlights both mentions"
	);
}

#[test]
fn a_long_press_on_a_message_reacts_to_it() {
	let mut chat = Chat::open();
	chat.shown();
	chat.follow("gpui-chat://conversation/1");
	chat.shown();
	chat.rows();

	chat.long_press("See you all Saturday!");
	let shown = chat.shown();
	for action in ["Copy text", "Share", "❤️", "👍"] {
		assert!(
			shown.iter().any(|shown| shown == action),
			"the sheet offers {action}"
		);
	}

	chat.tap("❤️");
	chat.shown();
	let bubble = chat
		.showing("See you all Saturday!")
		.into_iter()
		.find_map(|node| {
			chat.ancestry(node)
				.find(|node| chat.long_pressable.contains(node))
		})
		.expect("the message is still shown");
	assert!(
		chat.showing("❤️")
			.into_iter()
			.any(|heart| chat.ancestry(heart).any(|node| node == bubble)),
		"the message shows the reaction"
	);
}
