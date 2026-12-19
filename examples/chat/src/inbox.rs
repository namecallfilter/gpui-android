use std::cmp::Reverse;

use gpui::android::{
	AccessibleElement, ImeAction, NotificationStatus, TextInputState, WindowExt, text_input,
};
use gpui::components::{
	Badge, DismissRequest, ExtendedFloatingActionButton, IconButton, ListItem, ModalBottomSheet,
	Navigator, Scaffold, SheetState, SnackbarHost, SnackbarHostState, SnackbarVisuals, Theme,
	TopAppBar, TopAppBarScroll, TypeStyleExt,
};
use gpui::material_symbols::{CLOSE, EDIT, GROUP, NOTIFICATIONS, SEARCH};
use gpui::prelude::*;
use gpui::{
	AnyElement, Entity, FontWeight, ReadGlobal, Result, ScrollHandle, SharedString, Task,
	WeakEntity, Window, div, px,
};

use crate::conversation::{Body, Conversation};
use crate::people::{Tone, avatar, group_avatar};
use crate::sample::INCOMING;
use crate::{Screen, notification};

const AVATAR: f32 = 48.;

pub struct Inbox {
	conversations: Vec<Entity<Conversation>>,
	navigator: WeakEntity<Navigator<Screen>>,
	search: Entity<TextInputState>,
	scroll: ScrollHandle,
	bar: Entity<TopAppBarScroll>,
	people: Option<Entity<SheetState>>,
	snackbars: Entity<SnackbarHostState>,
	next_incoming: usize,
}

impl Inbox {
	pub fn new(
		conversations: Vec<Entity<Conversation>>, navigator: WeakEntity<Navigator<Screen>>,
		cx: &mut Context<Self>,
	) -> Self {
		let scroll = ScrollHandle::new();
		Self {
			conversations,
			navigator,
			search: cx.new(TextInputState::new),
			bar: cx.new(|cx| TopAppBarScroll::pinned(&scroll, cx)),
			scroll,
			people: None,
			snackbars: cx.new(|_| SnackbarHostState::default()),
			next_incoming: 0,
		}
	}

	fn open(&self, conversation: &Entity<Conversation>, cx: &mut Context<Self>) {
		let route = Screen::Thread(conversation.clone());
		let _ = self
			.navigator
			.update(cx, |navigator, cx| navigator.push(route, cx));
	}

	fn simulate(&mut self, cx: &mut Context<Self>) {
		let (id, text) = INCOMING[self.next_incoming % INCOMING.len()];
		self.next_incoming += 1;
		let Some(conversation) = self
			.conversations
			.iter()
			.find(|conversation| conversation.read(cx).id() == id)
		else {
			return;
		};
		let sender = conversation.read(cx).title().clone();
		let posted = notification::simulate(conversation.clone(), text, cx);
		self.snackbar(format!("{sender} will message you in a moment"), cx);
		let told: Task<Result<()>> = cx.spawn(async move |inbox, cx| {
			if posted.await? == NotificationStatus::Blocked {
				inbox.update(cx, |inbox, cx| {
					inbox.snackbar("Turn on notifications for Chat to see new messages", cx);
				})?;
			}
			Ok(())
		});
		told.detach_and_log_err(cx);
	}

	fn snackbar(&self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
		let visuals = SnackbarVisuals::new(message);
		self.snackbars
			.update(cx, |snackbars, cx| snackbars.show(visuals, cx))
			.detach();
	}

	fn start_chat(&mut self, cx: &mut Context<Self>) {
		self.people = Some(cx.new(SheetState::new));
		cx.notify();
	}

	fn row(conversation: &Entity<Conversation>, window: &Window, cx: &Context<Self>) -> ListItem {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let read = conversation.read(cx);
		let unread = read.unread();
		let leading = if read.is_group() {
			group_avatar(GROUP.svg(), Tone::Green, px(AVATAR), window)
		} else {
			avatar(&read.members()[0], px(AVATAR), window)
		};
		let time = read.last().sent.short(window.host_calendar());
		let trailing = div()
			.flex()
			.flex_col()
			.items_end()
			.gap(px(6.))
			.text_size(px(12.))
			.text_color(if unread > 0 {
				scheme.primary
			} else {
				scheme.on_surface_variant
			})
			.child(time)
			.when(unread > 0, |trailing| {
				trailing.child(
					Badge::new()
						.bg(scheme.primary)
						.text_color(scheme.on_primary)
						.child(unread.to_string()),
				)
			});
		let conversation = conversation.clone();
		ListItem::new(
			("conversation", read.id().0),
			div()
				.when(unread > 0, |title| title.font_weight(FontWeight::BOLD))
				.child(read.title().clone()),
		)
		.leading(leading)
		.supporting(
			div()
				.truncate()
				.when(unread > 0, |preview| {
					preview
						.text_color(scheme.on_surface)
						.font_weight(FontWeight::MEDIUM)
				})
				.child(read.preview()),
		)
		.trailing(trailing)
		.on_click(cx.listener(move |inbox, _, _, cx| inbox.open(&conversation, cx)))
	}

	fn search_field(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let searching = !self.search.read(cx).text().is_empty();
		div().px(px(16.)).pt(px(4.)).pb(px(8.)).child(
			div()
				.flex()
				.items_center()
				.gap(px(12.))
				.h(px(56.))
				.pl(px(16.))
				.pr(px(4.))
				.rounded_full()
				.bg(scheme.surface_container_high)
				.child(
					SEARCH
						.svg()
						.size(px(24.))
						.text_color(scheme.on_surface_variant),
				)
				.child(
					text_input(&self.search)
						.test_tag("search")
						.hint("Search conversations")
						.hint_color(scheme.on_surface_variant)
						.cursor_color(scheme.primary)
						.ime_action(ImeAction::Search)
						.flex_1()
						.type_style(theme.typography.body_large)
						.text_color(scheme.on_surface),
				)
				.when(searching, |field| {
					field.child(
						IconButton::standard("clear-search", "Clear search", CLOSE.svg()).on_click(
							cx.listener(|inbox, _, _, cx| {
								inbox
									.search
									.update(cx, |search, cx| search.set_text("", cx));
							}),
						),
					)
				}),
		)
	}

	fn people_sheet(&self, window: &Window, cx: &Context<Self>) -> Option<ModalBottomSheet> {
		let state = self.people.as_ref()?;
		let theme = Theme::global(cx);
		let people = self
			.conversations
			.iter()
			.filter(|conversation| !conversation.read(cx).is_group())
			.map(|conversation| {
				let read = conversation.read(cx);
				let person = read.members()[0];
				let conversation = conversation.clone();
				ListItem::new(("person", read.id().0), person.name)
					.leading(avatar(&person, px(40.), window))
					.on_click(cx.listener(move |inbox, _, _, cx| {
						inbox.people = None;
						cx.notify();
						inbox.open(&conversation, cx);
					}))
			});
		let close = cx.listener(|inbox, _: &DismissRequest, _, cx| {
			inbox.people = None;
			cx.notify();
		});
		Some(
			ModalBottomSheet::new(state, close)
				.pane_title("Start chat")
				.child(
					div()
						.px(px(24.))
						.pb(px(8.))
						.type_style(theme.typography.title_large)
						.child("Start chat"),
				)
				.children(people)
				.child(div().h(px(16.))),
		)
	}
}

impl Render for Inbox {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let query = self.search.read(cx).text().to_lowercase();
		let mut shown: Vec<&Entity<Conversation>> = self
			.conversations
			.iter()
			.filter(|conversation| has_query(conversation.read(cx), &query))
			.collect();
		shown.sort_by_key(|conversation| Reverse(conversation.read(cx).last().sent));
		let rows: Vec<AnyElement> = shown
			.into_iter()
			.map(|conversation| Self::row(conversation, window, cx).into_any_element())
			.collect();
		let empty = rows.is_empty().then(|| {
			div()
				.p(px(32.))
				.flex()
				.justify_center()
				.text_color(scheme.on_surface_variant)
				.child(format!("No conversations match “{query}”"))
		});
		let bar = TopAppBar::small("Messages").scroll(&self.bar).action(
			IconButton::standard(
				"simulate",
				"Simulate an incoming message",
				NOTIFICATIONS.svg(),
			)
			.on_click(cx.listener(|inbox, _, _, cx| inbox.simulate(cx))),
		);
		Scaffold::new()
			.type_style(theme.typography.body_large)
			.top_bar(bar)
			.floating_action_button(
				ExtendedFloatingActionButton::new("start-chat", "Start chat")
					.icon(EDIT.svg())
					.on_click(cx.listener(|inbox, _, _, cx| inbox.start_chat(cx))),
			)
			.snackbar_host(
				SnackbarHost::new("snackbars", self.snackbars.clone()).dismiss_icon(CLOSE.svg()),
			)
			.child(self.search_field(window, cx))
			.child(
				div()
					.id("conversations")
					.track_scroll(&self.scroll)
					.flex_1()
					.min_h(px(0.))
					.overflow_y_scroll()
					.children(rows)
					.children(empty)
					// Room for the floating action button under the last conversation.
					.child(div().h(px(88.))),
			)
			.children(self.people_sheet(window, cx))
	}
}

fn has_query(conversation: &Conversation, query: &str) -> bool {
	let has = |text: &str| text.to_lowercase().contains(query);
	query.is_empty()
		|| has(conversation.title())
		|| conversation.members().iter().any(|person| has(person.name))
		|| conversation
			.messages()
			.iter()
			.any(|message| matches!(&message.body, Body::Text(text) if has(text)))
}
