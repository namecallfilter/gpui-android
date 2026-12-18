use gpui::android::{AccessibleElement, StyledExt, TextInputState, text_input};
use gpui::components::{
	DismissRequest, IconButton, ModalBottomSheet, Scaffold, SheetState, Theme, TopAppBar,
	TypeStyleExt,
};
use gpui::material_symbols::{
	ADD, ARROW_BACK, CALL, DESCRIPTION, EVENT, IMAGE, LOCATION_ON, MORE_VERT, PERSON, PHOTO_CAMERA,
	SEND, Symbol,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, Div, Entity, ListAlignment, ListOffset, ListState, ReadGlobal, SharedString,
	Window, div, list, px, relative,
};

use crate::avatar::avatar;
use crate::content;
use crate::picture::framed;

const NAME: &str = "Maya Lin";
const AVATAR: f32 = 32.;
const ROUND: f32 = 20.;
const JOINED: f32 = 4.;
const LINES: usize = 5;

const ATTACHMENTS: [(&str, Symbol); 6] = [
	("Camera", PHOTO_CAMERA),
	("Gallery", IMAGE),
	("File", DESCRIPTION),
	("Location", LOCATION_ON),
	("Contact", PERSON),
	("Event", EVENT),
];

const PHOTOS: usize = 4;

#[derive(Debug, Clone, Copy)]
struct Place {
	first: bool,
	last: bool,
}

#[derive(Debug)]
struct Message {
	mine: bool,
	text: SharedString,
}

pub struct Chat {
	messages: Vec<Message>,
	list: ListState,
	text: Entity<TextInputState>,
	sheet: Entity<SheetState>,
	attaching: bool,
}

impl Chat {
	pub fn new(cx: &mut Context<Self>) -> Self {
		let messages: Vec<Message> = content::lines()
			.iter()
			.map(|line| Message {
				mine: line.mine,
				text: line.text.into(),
			})
			.collect();
		Self {
			list: ListState::new(messages.len(), ListAlignment::Bottom, px(0.)),
			messages,
			text: cx.new(TextInputState::new),
			sheet: cx.new(SheetState::new),
			attaching: false,
		}
	}

	fn send(&mut self, cx: &mut Context<Self>) {
		let text = self.text.read(cx).text().trim().to_owned();
		if text.is_empty() {
			return;
		}
		self.text.update(cx, |input, cx| input.set_text("", cx));
		let at = self.messages.len();
		self.messages.push(Message {
			mine: true,
			text: text.into(),
		});
		self.list.splice(at..at, 1);
		self.list.scroll_to(ListOffset {
			item_ix: at + 1,
			offset_in_item: px(0.),
		});
		cx.notify();
	}

	fn row(&self, index: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let message = &self.messages[index];
		let mine = message.mine;
		let joins = |other: Option<&Message>| other.is_some_and(|other| other.mine == mine);
		let place = Place {
			first: !index
				.checked_sub(1)
				.is_some_and(|before| joins(self.messages.get(before))),
			last: !joins(self.messages.get(index + 1)),
		};
		let (background, foreground) = if mine {
			(scheme.primary, scheme.on_primary)
		} else {
			(scheme.surface_container_high, scheme.on_surface)
		};
		let bubble = corners(div(), place, mine)
			.max_w(relative(0.78))
			.px(px(14.))
			.py(px(10.))
			.bg(background)
			.text_color(foreground)
			.type_style(theme.typography.body_large)
			.child(message.text.clone());
		let side = (!mine).then(|| {
			if place.last {
				avatar(initials(), 1, px(AVATAR), window, cx)
			} else {
				div().w(px(AVATAR)).flex_none()
			}
		});
		div()
			.flex()
			.w_full()
			.items_end()
			.gap(px(8.))
			.px(px(12.))
			.pt(px(if place.first { 16. } else { 2. }))
			.when(mine, Div::justify_end)
			.children(side)
			.child(bubble)
			.into_any_element()
	}

	fn composer(&self, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let blank = self.text.read(cx).text().trim().is_empty();
		let field = div()
			.flex()
			.flex_1()
			.min_w(px(0.))
			.items_center()
			.min_h(px(48.))
			.px(px(16.))
			.py(px(12.))
			.rounded(px(24.))
			.bg(scheme.surface_container_high)
			.child(
				text_input(&self.text)
					.test_tag("composer")
					.multi_line()
					.max_lines(LINES)
					.hint("Message")
					.hint_color(scheme.on_surface_variant)
					.cursor_color(scheme.primary)
					.w_full()
					.type_style(theme.typography.body_large)
					.text_color(scheme.on_surface),
			);
		div()
			.flex()
			.items_end()
			.gap(px(4.))
			.px(px(4.))
			.py(px(8.))
			.bg(scheme.surface)
			.child(
				IconButton::standard("attach", "Attach", ADD.svg()).on_click(cx.listener(
					|chat, _, _, cx| {
						chat.attaching = true;
						cx.notify();
					},
				)),
			)
			.child(field)
			.child(
				IconButton::filled("send", "Send", SEND.svg().auto_mirrored())
					.disabled(blank)
					.on_click(cx.listener(|chat, _, _, cx| chat.send(cx))),
			)
	}

	fn attachments(&self, window: &Window, cx: &Context<Self>) -> Option<ModalBottomSheet> {
		if !self.attaching {
			return None;
		}
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let typography = &theme.typography;
		let rows = ATTACHMENTS.chunks(3).map(|row| {
			div()
				.flex()
				.justify_around()
				.children(row.iter().map(|&(label, symbol)| {
					div()
						.flex()
						.flex_col()
						.items_center()
						.gap(px(8.))
						.w(px(88.))
						.child(
							div()
								.flex()
								.items_center()
								.justify_center()
								.size(px(56.))
								.rounded_full()
								.bg(scheme.secondary_container)
								.child(
									symbol
										.svg()
										.size(px(24.))
										.text_color(scheme.on_secondary_container),
								),
						)
						.child(
							div()
								.type_style(typography.label_medium)
								.text_color(scheme.on_surface)
								.child(label),
						)
				}))
		});
		let photos = content::stories().iter().take(PHOTOS).map(|story| {
			framed(story, 1., &scheme)
				.flex_1()
				.rounded(theme.shapes.medium)
		});
		let close = cx.listener(|chat, _: &DismissRequest, _, cx| {
			chat.attaching = false;
			cx.notify();
		});
		Some(
			ModalBottomSheet::new(&self.sheet, close)
				.pane_title("Attach")
				.child(
					div()
						.test_tag("attach-sheet")
						.flex()
						.flex_col()
						.gap(px(16.))
						.px(px(16.))
						.pb(px(24.))
						.child(
							div()
								.type_style(typography.title_medium)
								.text_color(scheme.on_surface)
								.child("Share"),
						)
						.children(rows)
						.child(
							div()
								.type_style(typography.title_small)
								.text_color(scheme.on_surface_variant)
								.child("Recent photos"),
						)
						.child(div().flex().gap(px(8.)).children(photos)),
				),
		)
	}
}

fn initials() -> String {
	NAME.split_whitespace()
		.filter_map(|word| word.chars().next())
		.collect()
}

fn corners(bubble: Div, place: Place, mine: bool) -> Div {
	let radius = |round: bool| px(if round { ROUND } else { JOINED });
	let round = px(ROUND);
	if mine {
		bubble
			.rounded_tl(round)
			.rounded_bl(round)
			.rounded_tr(radius(place.first))
			.rounded_br(radius(place.last))
	} else {
		bubble
			.rounded_tr(round)
			.rounded_br(round)
			.rounded_tl(radius(place.first))
			.rounded_bl(radius(place.last))
	}
}

impl Render for Chat {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let bar = TopAppBar::small(NAME)
			.subtitle("Active now")
			.navigation_icon(IconButton::standard(
				"back",
				"Back",
				ARROW_BACK.svg().auto_mirrored(),
			))
			.actions([
				IconButton::standard("call", "Call", CALL.svg()),
				IconButton::standard("more", "More options", MORE_VERT.svg()),
			]);
		let rows = cx.processor(|chat: &mut Self, index, window, cx| chat.row(index, window, cx));
		Scaffold::new()
			.type_style(theme.typography.body_large)
			.top_bar(bar)
			.child(
				div()
					.flex_1()
					.min_h(px(0.))
					.test_tag("thread")
					.child(list(self.list.clone(), rows).size_full()),
			)
			.child(self.composer(window, cx))
			.children(self.attachments(window, cx))
	}
}
