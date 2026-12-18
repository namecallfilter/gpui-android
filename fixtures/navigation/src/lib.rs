//! Exercises `TabNavigator` with independent per-tab stacks, `push_for_result` replies,
//! `gpui-navigation://` deep links with synthesized parent back-stacks, and saving/restoring
//! navigation state across Android process death.

use anyhow::ensure;
use gpui::android::{
	AppExt, Intents, RestoredState, SafeAreaElement, SaveState, TextInputState, text_input,
};
use gpui::prelude::*;
use gpui::{
	AnyView, App, Application, Entity, Result, Subscription, Task, WeakEntity, Window,
	WindowHandle, WindowOptions, black, div, px, rgb, white,
};
use gpui_android_components::{
	Button, LinkParams, Links, Navigator, Route, Tab, TabNavigator, TabRow, Theme,
};
use serde::{Deserialize, Serialize};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const MESSAGES: u32 = 40;
const CONTACTS: u32 = 5;

const FIELD: u32 = 0xdd_e4ee;

/// A screen of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
	Inbox,
	Message(u32),
	/// The reply to a message, which returns its text to the message once it is sent.
	Reply(u32),
	Contacts,
	Contact(u32),
	Notes,
}

impl Page {
	fn title(self) -> String {
		match self {
			Self::Inbox => "Messages".to_owned(),
			Self::Message(id) => format!("Message {id}"),
			Self::Reply(id) => format!("Reply to message {id}"),
			Self::Contacts => "People".to_owned(),
			Self::Contact(id) => format!("Contact {id}"),
			Self::Notes => "Your notes".to_owned(),
		}
	}
}

impl Route for Page {
	fn parent(&self) -> Option<Self> {
		match *self {
			Self::Inbox | Self::Contacts | Self::Notes => None,
			Self::Message(_) => Some(Self::Inbox),
			Self::Reply(id) => Some(Self::Message(id)),
			Self::Contact(_) => Some(Self::Contacts),
		}
	}
}

const TABS: [(&str, Page); 3] = [
	("Inbox", Page::Inbox),
	("Contacts", Page::Contacts),
	("Notes", Page::Notes),
];

/// The links that open the app: `gpui-navigation://inbox`, `gpui-navigation://contacts` and
/// `gpui-navigation://notes` open a tab at its first screen, and `gpui-navigation://inbox/7`,
/// `gpui-navigation://inbox/7/reply` and `gpui-navigation://contacts/3` a message, a reply and a
/// contact.
#[must_use]
pub fn links() -> Links<Page> {
	let id = |link: &LinkParams<'_>| link.get("id")?.parse().ok();
	Links::new()
		.link("gpui-navigation://inbox", |_| Some(Page::Inbox))
		.link("gpui-navigation://contacts", |_| Some(Page::Contacts))
		.link("gpui-navigation://notes", |_| Some(Page::Notes))
		.link("gpui-navigation://inbox/{id}", move |link| {
			Some(Page::Message(id(link)?))
		})
		.link("gpui-navigation://inbox/{id}/reply", move |link| {
			Some(Page::Reply(id(link)?))
		})
		.link("gpui-navigation://contacts/{id}", move |link| {
			Some(Page::Contact(id(link)?))
		})
}

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
	tab: usize,
	stacks: Vec<Vec<Page>>,
}

impl Saved {
	fn of(tabs: &TabNavigator<Page>, cx: &App) -> Self {
		let stacks = tabs.tabs().map(|tab| {
			let tab = tab.expect("`TabNavigator::new` makes every tab at once");
			tab.read(cx).routes().copied().collect()
		});
		Self {
			tab: tabs.selected(),
			stacks: stacks.collect(),
		}
	}

	fn restore(self, tabs: &mut TabNavigator<Page>, cx: &mut Context<TabNavigator<Page>>) {
		for (index, stack) in self.stacks.into_iter().enumerate() {
			tabs.tab(index, cx)
				.update(cx, |navigator, cx| navigator.set_stack(stack, cx));
		}
		tabs.select(self.tab, cx);
	}
}

/// The app's window: the tabs, with a row that selects them over them.
pub struct Navigation {
	tabs: Entity<TabNavigator<Page>>,
	_saving: Subscription,
}

impl Render for Navigation {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let selected = self.tabs.read(cx).selected();
		let row = TABS.iter().enumerate().map(|(index, &(name, _))| {
			let tabs = self.tabs.clone();
			Tab::new(name, name).on_click(move |_, _, cx| {
				tabs.update(cx, |tabs, cx| tabs.select(index, cx));
			})
		});
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.text_color(black())
			.child(TabRow::primary("tabs", selected).tabs(row))
			.child(div().flex_1().child(self.tabs.clone()))
	}
}

/// Opens the app's window, with the tabs as the app kept them before Android killed its process,
/// and follows the links that open the app.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Navigation>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| {
			let roots = TABS.map(|(_, root)| root);
			let tabs = cx.new(|cx| TabNavigator::new(roots, |&page, cx| screen(page, cx), cx));
			restore(tabs.downgrade(), cx).detach_and_log_err(cx);
			follow_links(tabs.downgrade(), cx).detach_and_log_err(cx);
			Navigation {
				_saving: cx.observe(&tabs, |_, tabs, cx| save(&tabs, cx)),
				tabs,
			}
		})
	})
}

fn save(tabs: &Entity<TabNavigator<Page>>, cx: &mut App) {
	let saved = Saved::of(tabs.read(cx), cx);
	let state = serde_json::to_string(&saved).expect("routes are written as JSON");
	let save = cx.call_host(&SaveState {
		state: Some(&state),
	});
	cx.foreground_executor().spawn(save).detach_and_log_err(cx);
}

fn restore(tabs: WeakEntity<TabNavigator<Page>>, cx: &mut App) -> Task<Result<()>> {
	let restored = cx.call_host(&RestoredState);
	cx.spawn(async move |cx| {
		let Some(state) = restored.await? else {
			return Ok(());
		};
		let saved: Saved = serde_json::from_str(&state)?;
		ensure!(
			saved.tab < TABS.len()
				&& saved.stacks.len() == TABS.len()
				&& saved.stacks.iter().all(|stack| !stack.is_empty()),
			"the app kept tabs of another shape: {state}"
		);
		tabs.update(cx, |tabs, cx| saved.restore(tabs, cx))
	})
}

fn follow_links(tabs: WeakEntity<TabNavigator<Page>>, cx: &mut App) -> Task<Result<()>> {
	let links = links();
	let mut intents = cx.open_host_stream(&Intents);
	cx.spawn(async move |cx| {
		while let Some(intent) = intents.next().await {
			if let Some(route) = intent?.data.and_then(|link| links.route(&link)) {
				tabs.update(cx, |tabs, cx| tabs.open(route, cx))?;
			}
		}
		Ok(())
	})
}

fn screen(page: Page, cx: &mut Context<Navigator<Page>>) -> AnyView {
	let navigator = cx.weak_entity();
	match page {
		Page::Inbox => cx
			.new(|_| List {
				page,
				rows: (1..=MESSAGES).map(Page::Message).collect(),
				navigator,
			})
			.into(),
		Page::Contacts => cx
			.new(|_| List {
				page,
				rows: (1..=CONTACTS).map(Page::Contact).collect(),
				navigator,
			})
			.into(),
		Page::Message(id) => cx
			.new(|_| Message {
				id,
				navigator,
				reply: None,
			})
			.into(),
		Page::Reply(id) => cx
			.new(|cx| Reply {
				id,
				navigator,
				text: cx.new(TextInputState::new),
			})
			.into(),
		Page::Contact(_) => cx.new(|_| Titled(page)).into(),
		Page::Notes => cx
			.new(|cx| Notes {
				note: cx.new(TextInputState::new),
			})
			.into(),
	}
}

fn titled(page: Page) -> gpui::Div {
	div()
		.flex()
		.flex_col()
		.size_full()
		.gap_y(px(8.))
		.p_4()
		.bg(white())
		.child(page.title())
}

struct List {
	page: Page,
	rows: Vec<Page>,
	navigator: WeakEntity<Navigator<Page>>,
}

impl Render for List {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		let rows = self.rows.iter().enumerate().map(|(index, &row)| {
			let navigator = self.navigator.clone();
			div()
				.id(("row", index))
				.p_4()
				.child(format!("Open {}", row.title().to_lowercase()))
				.on_click(move |_, _, cx| {
					let _ = navigator.update(cx, |navigator, cx| navigator.push(row, cx));
				})
		});
		titled(self.page).child(div().id("rows").flex_1().overflow_y_scroll().children(rows))
	}
}

struct Message {
	id: u32,
	navigator: WeakEntity<Navigator<Page>>,
	reply: Option<String>,
}

impl Message {
	fn reply(&mut self, cx: &mut Context<Self>) {
		let reply = Page::Reply(self.id);
		let Ok(sent) = self.navigator.update(cx, |navigator, cx| {
			navigator.push_for_result::<String>(reply, cx)
		}) else {
			return;
		};
		cx.spawn(async move |message, cx| {
			if let Some(text) = sent.await {
				let _ = message.update(cx, |message, cx| {
					message.reply = Some(text);
					cx.notify();
				});
			}
		})
		.detach();
	}
}

impl Render for Message {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let reply = self.reply.as_ref().map_or_else(
			|| "No reply yet".to_owned(),
			|reply| format!("Replied: {reply}"),
		);
		titled(Page::Message(self.id)).child(reply).child(
			Button::filled("reply", "Reply")
				.on_click(cx.listener(|message, _, _, cx| message.reply(cx))),
		)
	}
}

struct Reply {
	id: u32,
	navigator: WeakEntity<Navigator<Page>>,
	text: Entity<TextInputState>,
}

impl Render for Reply {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		titled(Page::Reply(self.id))
			.child(text_input(&self.text).hint("Reply").p_2().bg(rgb(FIELD)))
			.child(
				Button::filled("send", "Send").on_click(cx.listener(|reply, _, _, cx| {
					let text = reply.text.read(cx).text().to_string();
					let _ = reply.navigator.update(cx, |navigator, cx| {
						navigator.pop_with_result(text, cx);
					});
				})),
			)
	}
}

struct Titled(Page);

impl Render for Titled {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		titled(self.0)
	}
}

struct Notes {
	note: Entity<TextInputState>,
}

impl Render for Notes {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		titled(Page::Notes).child(text_input(&self.note).hint("Note").p_2().bg(rgb(FIELD)))
	}
}
