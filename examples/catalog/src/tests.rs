use std::collections::HashMap;

use gpui::android::{NodeId, Settled, TestApp};
use gpui::material_symbols::MaterialSymbols;
use gpui_android_wire::{Batch, NodeKind, Op, Prop, PropChange, PropId, Rgba};

const LIGHT_ON_SURFACE: Rgba = Rgba(0x1d1b_20ff);
const DARK_ON_SURFACE: Rgba = Rgba(0xe6e0_e9ff);
const BASELINE_ON_PRIMARY_CONTAINER: Rgba = Rgba(0x4f37_8bff);

#[derive(Default)]
struct Node {
	kind: Option<NodeKind>,
	parent: Option<NodeId>,
	text: Option<String>,
	label: Option<String>,
	clickable: bool,
	text_color: Option<Rgba>,
}

struct Catalog {
	app: TestApp,
	nodes: HashMap<NodeId, Node>,
}

impl Catalog {
	fn open() -> Self {
		let mut app = TestApp::with_assets(MaterialSymbols);
		app.update(crate::open).expect("the app has no window yet");
		let mut catalog = Self {
			app,
			nodes: HashMap::new(),
		};
		catalog.sync();
		catalog
	}

	fn sync(&mut self) {
		loop {
			let batches = self.app.take_batches();
			if batches.is_empty() {
				return;
			}
			let mut animations = Vec::new();
			for bytes in &batches {
				let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
				for op in batch.ops() {
					if let Op::AnimateValue {
						value,
						token,
						target,
						..
					} = op
					{
						animations.push((value, token, target));
					} else {
						self.apply(op);
					}
				}
			}
			for (value, token, target) in animations {
				self.app
					.value_settled(value, token, Settled::Completed(target));
			}
		}
	}

	fn apply(&mut self, op: Op<'_>) {
		match op {
			Op::Create { node, kind } => {
				self.nodes.insert(node, Node {
					kind: Some(kind),
					..Node::default()
				});
			}
			Op::Delete { node } => {
				self.nodes.remove(&node);
			}
			Op::SetChildren { node, children } => {
				for child in children {
					self.nodes.entry(child).or_default().parent = Some(node);
				}
			}
			Op::SetProps { node, props } => {
				let node = self.nodes.entry(node).or_default();
				for change in props {
					match change {
						PropChange::Set(Prop::Text(text)) => node.text = Some(text.to_owned()),
						PropChange::Set(Prop::AccessibilityLabel(label)) => {
							node.label = Some(label.to_owned());
						}
						PropChange::Set(Prop::Clickable(clickable)) => node.clickable = clickable,
						PropChange::Set(Prop::TextColor(color)) => node.text_color = Some(color),
						PropChange::Reset(PropId::Text) => node.text = None,
						PropChange::Reset(PropId::AccessibilityLabel) => node.label = None,
						PropChange::Reset(PropId::Clickable) => node.clickable = false,
						PropChange::Reset(PropId::TextColor) => node.text_color = None,
						_ => {}
					}
				}
			}
			_ => {}
		}
	}

	fn texts(&self, text: &str) -> Vec<NodeId> {
		self.nodes
			.iter()
			.filter(|(_, node)| node.text.as_deref() == Some(text))
			.map(|(&id, _)| id)
			.collect()
	}

	fn shows(&self, text: &str) -> bool {
		!self.texts(text).is_empty()
	}

	fn clickable(&self, node: NodeId) -> Option<NodeId> {
		let mut at = Some(node);
		while let Some(id) = at {
			let node = self.nodes.get(&id)?;
			if node.clickable {
				return Some(id);
			}
			at = node.parent;
		}
		None
	}

	fn click_text(&mut self, text: &str) {
		let controls: Vec<NodeId> = self
			.texts(text)
			.into_iter()
			.filter_map(|node| self.clickable(node))
			.collect();
		assert_eq!(controls.len(), 1, "one control shows {text:?}");
		self.app.click(controls[0]);
		self.sync();
	}

	fn click_label(&mut self, label: &str) {
		let labelled: Vec<NodeId> = self
			.nodes
			.iter()
			.filter(|(_, node)| node.label.as_deref() == Some(label))
			.map(|(&id, _)| id)
			.collect();
		assert_eq!(labelled.len(), 1, "one node is labelled {label:?}");
		self.app.click(labelled[0]);
		self.sync();
	}

	fn click_tag(&mut self, tag: &str) {
		let node = self
			.app
			.find_tag(tag)
			.unwrap_or_else(|| panic!("nothing is tagged {tag:?}"));
		self.app.click(node);
		self.sync();
	}

	fn type_in_field(&mut self, text: &str) {
		let fields: Vec<NodeId> = self
			.nodes
			.iter()
			.filter(|(_, node)| node.kind == Some(NodeKind::TextInput))
			.map(|(&id, _)| id)
			.collect();
		assert_eq!(fields.len(), 1, "one text field is shown");
		self.app.edit_text(fields[0], 1, text);
		self.sync();
	}

	fn text_color(&self, text: &str) -> Rgba {
		let colors: Vec<Rgba> = self
			.texts(text)
			.into_iter()
			.filter_map(|node| self.nodes[&node].text_color)
			.collect();
		let (&first, rest) = colors
			.split_first()
			.unwrap_or_else(|| panic!("no text shows {text:?} in a color"));
		assert!(
			rest.iter().all(|&color| color == first),
			"each text that shows {text:?} is one color"
		);
		first
	}
}

#[test]
fn a_card_opens_its_component_s_screen_and_back_returns_home() {
	let mut catalog = Catalog::open();
	assert!(catalog.shows("Sliders") && !catalog.shows("Continuous"));

	catalog.click_text("Sliders");
	assert!(
		catalog.shows("Continuous"),
		"the sliders' screen shows its demos"
	);

	catalog.click_label("Back");
	assert!(
		!catalog.shows("Continuous"),
		"back takes the sliders' screen away"
	);
	assert!(catalog.shows("Buttons"), "home is shown again");
}

#[test]
fn the_search_field_narrows_the_cards_to_the_components_that_match() {
	let mut catalog = Catalog::open();
	assert!(catalog.shows("Buttons") && catalog.shows("Sliders"));

	catalog.type_in_field("slid");
	assert!(catalog.shows("Sliders") && catalog.shows("Range sliders"));
	assert!(!catalog.shows("Buttons") && !catalog.shows("Checkboxes"));

	catalog.type_in_field("FABs & FAB");
	assert!(catalog.shows("FABs & FAB menus") && !catalog.shows("Sliders"));

	catalog.type_in_field("zzz");
	assert!(catalog.shows("No components match"));
}

#[test]
fn a_category_chip_shows_that_category_s_cards_alone() {
	let mut catalog = Catalog::open();

	catalog.click_text("Selection");
	assert!(catalog.shows("Checkboxes") && catalog.shows("Date pickers"));
	assert!(!catalog.shows("Buttons") && !catalog.shows("Badges"));

	catalog.click_text("All");
	assert!(catalog.shows("Buttons") && catalog.shows("Checkboxes"));
}

#[test]
fn the_theme_inspector_sets_the_app_dark_light_and_seeded() {
	let mut catalog = Catalog::open();
	assert_eq!(catalog.text_color("Material 3"), LIGHT_ON_SURFACE);

	catalog.click_label("Theme");
	catalog.click_text("Dark");
	assert_eq!(catalog.text_color("Material 3"), DARK_ON_SURFACE);

	catalog.click_text("Light");
	assert_eq!(catalog.text_color("Material 3"), LIGHT_ON_SURFACE);
	assert_eq!(
		catalog.text_color("Material 3 Expressive"),
		BASELINE_ON_PRIMARY_CONTAINER
	);

	catalog.click_tag("seed Teal");
	assert_ne!(
		catalog.text_color("Material 3 Expressive"),
		BASELINE_ON_PRIMARY_CONTAINER,
		"a seed gives the app colors of its own"
	);
}
