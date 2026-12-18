use gpui::android::{
	AccessibleElement, AppExt, GestureElement, ListElement, LongPressEvent, Share, StyledExt,
	WindowExt,
};
use gpui::components::{
	DismissRequest, Divider, IconButton, ListItem, ModalBottomSheet, Navigator, Scaffold,
	SheetState, Theme, TopAppBar, TypeStyleExt,
};
use gpui::material_symbols::{ARROW_BACK, ARROW_DOWNWARD, CONTENT_COPY, SHARE};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, ClipboardItem, Div, Entity, FontWeight, HighlightStyle, ListOffset,
	ListScrollEvent, ObjectFit, Pixels, ReadGlobal, SharedString, StyledText, Subscription,
	WeakEntity, Window, div, img, list, px, relative,
};

use crate::composer::Composer;
use crate::conversation::{Author, Body, Conversation, ConversationEvent, Message, Row};
use crate::people::avatar;
use crate::sent::day_label;
use crate::{Screen, mention};

/// The emoji that the sheet offers to react with.
pub const REACTIONS: [&str; 6] = ["❤️", "👍", "😂", "😮", "😢", "🙏"];

const ROUND: f32 = 20.;
const JOINED: f32 = 4.;
const AVATAR: f32 = 32.;

pub struct Thread {
	conversation: Entity<Conversation>,
	navigator: WeakEntity<Navigator<Screen>>,
	composer: Entity<Composer>,
	away: bool,
	unseen: usize,
	sheet: Entity<SheetState>,
	selected: Option<usize>,
	_events: Subscription,
}

#[derive(Debug, Clone, Copy)]
struct Place {
	first: bool,
	last: bool,
}

impl Thread {
	pub fn new(
		conversation: Entity<Conversation>, navigator: WeakEntity<Navigator<Screen>>,
		cx: &mut Context<Self>,
	) -> Self {
		conversation.update(cx, Conversation::mark_read);
		let away = cx.listener(|thread: &mut Self, event: &ListScrollEvent, _, cx| {
			if thread.away != event.is_scrolled {
				thread.away = event.is_scrolled;
				if !thread.away {
					thread.unseen = 0;
				}
				cx.notify();
			}
		});
		conversation.read(cx).list().set_scroll_handler(away);
		let events = cx.subscribe(
			&conversation,
			|thread, conversation, event, cx| match event {
				ConversationEvent::Received => {
					conversation.update(cx, Conversation::mark_read);
					if thread.away {
						thread.unseen += 1;
						cx.notify();
					}
				}
				ConversationEvent::Sent => thread.show_latest(cx),
			},
		);
		Self {
			composer: cx.new(|cx| Composer::new(conversation.clone(), cx)),
			conversation,
			navigator,
			away: false,
			unseen: 0,
			sheet: cx.new(SheetState::new),
			selected: None,
			_events: events,
		}
	}

	fn show_latest(&mut self, cx: &mut Context<Self>) {
		let list = self.conversation.read(cx).list();
		list.scroll_to(ListOffset {
			item_ix: list.item_count(),
			offset_in_item: px(0.),
		});
		self.unseen = 0;
		cx.notify();
	}

	fn open_actions(&mut self, index: usize, cx: &mut Context<Self>) {
		self.selected = Some(index);
		cx.notify();
	}

	fn close_actions(&mut self, cx: &mut Context<Self>) {
		let hidden = self.sheet.update(cx, SheetState::hide);
		cx.spawn(async move |thread, cx| {
			hidden.await;
			let _ = thread.update(cx, |thread, cx| {
				if !thread.sheet.read(cx).is_visible() {
					thread.selected = None;
					cx.notify();
				}
			});
		})
		.detach();
	}

	fn react(&mut self, index: usize, emoji: &'static str, cx: &mut Context<Self>) {
		self.conversation
			.update(cx, |conversation, cx| conversation.react(index, emoji, cx));
		self.close_actions(cx);
	}

	fn copy(&mut self, text: &str, cx: &mut Context<Self>) {
		cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
		self.close_actions(cx);
	}

	fn share(&mut self, text: &str, cx: &mut Context<Self>) {
		cx.foreground_executor()
			.spawn(cx.call_host(&Share::Text(text)))
			.detach_and_log_err(cx);
		self.close_actions(cx);
	}

	fn row(&self, item: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
		let conversation = self.conversation.read(cx);
		match conversation.rows()[item] {
			Row::Day(day) => day_header(day_label(day, window.host_calendar()), window, cx),
			Row::Message(index) => Self::message(conversation, index, window, cx),
		}
	}

	fn message(
		conversation: &Conversation, index: usize, window: &Window, cx: &Context<Self>,
	) -> AnyElement {
		let scheme = Theme::global(cx).colors.scheme(window);
		let messages = conversation.messages();
		let message = &messages[index];
		let joins = |other: Option<&Message>| {
			other.is_some_and(|other| {
				other.author == message.author && other.sent.is_near(message.sent)
			})
		};
		let place = Place {
			first: !index
				.checked_sub(1)
				.is_some_and(|before| joins(messages.get(before))),
			last: !joins(messages.get(index + 1)),
		};
		let member = match message.author {
			Author::Me => None,
			Author::Member(member) => Some(&conversation.members()[member]),
		};
		let mine = member.is_none();
		let long_press = cx.listener(move |thread: &mut Self, _: &LongPressEvent, _, cx| {
			thread.open_actions(index, cx);
		});
		let content = content(
			&message.body,
			place,
			mine,
			&conversation.names(),
			window,
			cx,
		);
		let reaction = message
			.reaction
			.map(|emoji| reaction(emoji, mine, window, cx));
		let sender = member
			.filter(|_| conversation.is_group() && place.first)
			.map(|person| {
				div()
					.pl(px(12.))
					.pb(px(4.))
					.text_size(px(12.))
					.font_weight(FontWeight::MEDIUM)
					.text_color(scheme.on_surface_variant)
					.child(person.first_name())
			});
		let bubble = div()
			.id(("message", index))
			.flex()
			.flex_col()
			.max_w(relative(0.78))
			.map(|column| at_author_side(column, mine))
			.children(sender)
			.child(
				div()
					.relative()
					.when(reaction.is_some(), |wrapper| wrapper.pb(px(16.)))
					.child(content)
					.children(reaction),
			)
			.on_long_press(long_press);
		let side = member.map(|person| {
			if place.last {
				avatar(person, px(AVATAR), window)
			} else {
				div().w(px(AVATAR)).flex_none()
			}
		});
		let time = place.last.then(|| {
			div()
				.pt(px(4.))
				.when(!mine, |time| time.pl(px(AVATAR + 8.)))
				.text_size(px(12.))
				.text_color(scheme.on_surface_variant)
				.child(message.sent.time())
		});
		div()
			.flex()
			.flex_col()
			.w_full()
			.px(px(12.))
			.pt(px(if place.first { 16. } else { 2. }))
			.map(|column| at_author_side(column, mine))
			.child(
				div()
					.flex()
					.w_full()
					.items_end()
					.gap(px(8.))
					.when(mine, Div::justify_end)
					.children(side)
					.child(bubble),
			)
			.children(time)
			.into_any_element()
	}

	fn jump(&self, window: &Window, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
		if !self.away {
			return None;
		}
		let scheme = Theme::global(cx).colors.scheme(window);
		let label: SharedString = match self.unseen {
			0 => "Latest messages".into(),
			1 => "1 new message".into(),
			unseen => format!("{unseen} new messages").into(),
		};
		Some(
			div()
				.absolute()
				.bottom(px(12.))
				.left_0()
				.right_0()
				.flex()
				.justify_center()
				.child(
					div()
						.id("jump")
						.test_tag("jump")
						.flex()
						.items_center()
						.gap(px(8.))
						.pl(px(12.))
						.pr(px(16.))
						.py(px(10.))
						.rounded_full()
						.bg(scheme.secondary_container)
						.text_color(scheme.on_secondary_container)
						.text_size(px(14.))
						.font_weight(FontWeight::MEDIUM)
						.shadow_md()
						.child(
							ARROW_DOWNWARD
								.svg()
								.size(px(18.))
								.text_color(scheme.on_secondary_container),
						)
						.child(label)
						.on_click(cx.listener(|thread, _, _, cx| thread.show_latest(cx))),
				),
		)
	}

	fn actions(&self, window: &Window, cx: &Context<Self>) -> Option<ModalBottomSheet> {
		let index = self.selected?;
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let message = &self.conversation.read(cx).messages()[index];
		let reactions = REACTIONS.iter().map(|&emoji| {
			div()
				.id(emoji)
				.flex()
				.items_center()
				.justify_center()
				.size(px(52.))
				.rounded_full()
				.text_size(px(28.))
				.when(message.reaction == Some(emoji), |chosen| {
					chosen.bg(scheme.secondary_container)
				})
				.active(|pressed| pressed.bg(scheme.surface_container_highest))
				.child(emoji)
				.on_click(cx.listener(move |thread, _, _, cx| thread.react(index, emoji, cx)))
		});
		let icon = |symbol: gpui::Svg| symbol.size(px(24.)).text_color(scheme.on_surface_variant);
		let text = match &message.body {
			Body::Text(text) => Some(text.clone()),
			Body::Photo(_) | Body::Sticker(_) => None,
		};
		let sheet = ModalBottomSheet::new(
			&self.sheet,
			cx.listener(|thread, _: &DismissRequest, _, cx| {
				thread.selected = None;
				cx.notify();
			}),
		)
		.pane_title("Message actions")
		.child(
			div()
				.flex()
				.justify_around()
				.px(px(16.))
				.pb(px(12.))
				.children(reactions),
		);
		Some(
			sheet
				.when_some(text, |sheet, text| {
					let shared = text.clone();
					sheet
						.child(Divider::horizontal())
						.child(
							ListItem::new("copy", "Copy text")
								.leading(icon(CONTENT_COPY.svg()))
								.on_click(cx.listener(move |thread, _, _, cx| {
									thread.copy(&text, cx);
								})),
						)
						.child(
							ListItem::new("share", "Share")
								.leading(icon(SHARE.svg()))
								.on_click(cx.listener(move |thread, _, _, cx| {
									thread.share(&shared, cx);
								})),
						)
				})
				.child(div().h(px(16.))),
		)
	}
}

fn content(
	body: &Body, place: Place, mine: bool, names: &[&str], window: &Window, cx: &App,
) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	match body {
		Body::Text(text) => {
			let (background, foreground, mention_color) = if mine {
				(scheme.primary, scheme.on_primary, scheme.on_primary)
			} else {
				(
					scheme.surface_container_high,
					scheme.on_surface,
					scheme.primary,
				)
			};
			let highlight = HighlightStyle {
				color: Some(mention_color.into()),
				font_weight: Some(FontWeight::BOLD),
				..HighlightStyle::default()
			};
			let mentions = mention::mentions(text, names)
				.into_iter()
				.map(|range| (range, highlight.clone()));
			corners(div(), place, mine)
				.px(px(14.))
				.py(px(10.))
				.bg(background)
				.text_color(foreground)
				.type_style(theme.typography.body_large)
				.child(StyledText::new(text.clone()).with_highlights(mentions))
		}
		Body::Photo(uri) => corners(div(), place, mine)
			.w(px(240.))
			.h(px(180.))
			.overflow_hidden()
			.bg(scheme.surface_container_high)
			.child(img(uri.clone()).size_full().object_fit(ObjectFit::Cover)),
		Body::Sticker(uri) => div()
			.size(px(148.))
			.rounded(px(24.))
			.overflow_hidden()
			.child(img(uri.clone()).size_full().object_fit(ObjectFit::Cover)),
	}
}

fn at_author_side<E: Styled>(column: E, mine: bool) -> E {
	if mine {
		column.items_end()
	} else {
		column.items_start()
	}
}

fn reaction(emoji: &'static str, mine: bool, window: &Window, cx: &App) -> Div {
	let scheme = Theme::global(cx).colors.scheme(window);
	div()
		.absolute()
		.bottom_0()
		.map(|pill| {
			if mine {
				pill.right(px(10.))
			} else {
				pill.left(px(10.))
			}
		})
		.px(px(6.))
		.py(px(1.))
		.rounded_full()
		.border_2()
		.border_color(scheme.surface)
		.bg(scheme.surface_container_highest)
		.text_size(px(14.))
		.child(emoji)
}

fn corners(bubble: Div, place: Place, mine: bool) -> Div {
	let radius = |round: bool| px(if round { ROUND } else { JOINED });
	let (top, bottom): (Pixels, Pixels) = (radius(place.first), radius(place.last));
	let round = px(ROUND);
	if mine {
		bubble
			.rounded_tl(round)
			.rounded_bl(round)
			.rounded_tr(top)
			.rounded_br(bottom)
	} else {
		bubble
			.rounded_tr(round)
			.rounded_br(round)
			.rounded_tl(top)
			.rounded_bl(bottom)
	}
}

fn day_header(label: SharedString, window: &Window, cx: &App) -> AnyElement {
	let scheme = Theme::global(cx).colors.scheme(window);
	div()
		.flex()
		.w_full()
		.justify_center()
		.py(px(8.))
		.child(
			div()
				.px(px(12.))
				.py(px(4.))
				.rounded_full()
				.bg(scheme.surface_container_highest)
				.text_color(scheme.on_surface_variant)
				.text_size(px(12.))
				.font_weight(FontWeight::MEDIUM)
				.child(label),
		)
		.into_any_element()
}

impl Render for Thread {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let conversation = self.conversation.read(cx);
		let subtitle: Option<SharedString> = match (conversation.typing(), conversation.is_group())
		{
			(Some(person), true) => Some(format!("{} is typing…", person.first_name()).into()),
			(Some(_), false) => Some("typing…".into()),
			(None, true) => Some(conversation.names().join(", ").into()),
			(None, false) => None,
		};
		let back = IconButton::standard("back", "Back", ARROW_BACK.svg().auto_mirrored()).on_click(
			cx.listener(|thread, _, _, cx| {
				let _ = thread.navigator.update(cx, Navigator::pop);
			}),
		);
		let bar = TopAppBar::small(conversation.title().clone())
			.navigation_icon(back)
			.when_some(subtitle, TopAppBar::subtitle);
		let headers: Vec<usize> = conversation
			.rows()
			.iter()
			.enumerate()
			.filter_map(|(item, row)| matches!(row, Row::Day(_)).then_some(item))
			.collect();
		let list_state = conversation.list().clone();
		let rows = cx.processor(|thread: &mut Self, item, window, cx| thread.row(item, window, cx));
		Scaffold::new()
			.type_style(theme.typography.body_large)
			.top_bar(bar)
			.child(
				div()
					.relative()
					.flex_1()
					.min_h(px(0.))
					.child(list(list_state, rows).sticky_headers(headers).size_full())
					.children(self.jump(window, cx)),
			)
			.child(self.composer.clone())
			.children(self.actions(window, cx))
	}
}
