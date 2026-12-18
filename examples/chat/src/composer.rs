use gpui::android::{
	AccessibleElement, AppExt, HapticFeedback, MediaKind, PickMedia, StyledExt, TextInputState,
	text_input,
};
use gpui::components::{IconButton, InputChip, Theme, TypeStyleExt};
use gpui::material_symbols::{IMAGE, SEND};
use gpui::prelude::*;
use gpui::{Entity, FontWeight, HighlightStyle, ReadGlobal, SharedUri, Window, div, px};

use crate::conversation::{Body, Conversation};
use crate::mention;
use crate::people::avatar;

const LINES: usize = 5;
const PHOTOS: u32 = 4;

pub struct Composer {
	conversation: Entity<Conversation>,
	text: Entity<TextInputState>,
}

impl Composer {
	pub fn new(conversation: Entity<Conversation>, cx: &mut Context<Self>) -> Self {
		Self {
			conversation,
			text: cx.new(TextInputState::new),
		}
	}

	fn send(&mut self, cx: &mut Context<Self>) {
		let text = self.text.read(cx).text().trim().to_owned();
		if text.is_empty() {
			return;
		}
		self.text.update(cx, |input, cx| input.set_text("", cx));
		self.conversation.update(cx, |conversation, cx| {
			conversation.send(Body::Text(text.into()), cx);
		});
		cx.perform_haptic_feedback(HapticFeedback::Confirm);
	}

	fn attach(cx: &mut Context<Self>) {
		let pick = cx.call_host(&PickMedia {
			kind: MediaKind::Images,
			limit: PHOTOS,
		});
		cx.spawn(async move |composer, cx| {
			let photos = pick.await?;
			composer.update(cx, |composer, cx| {
				composer.conversation.update(cx, |conversation, cx| {
					for photo in photos {
						conversation.send(Body::Photo(SharedUri::from(photo)), cx);
					}
				});
			})
		})
		.detach_and_log_err(cx);
	}

	fn mention(&mut self, name: &str, cx: &mut Context<Self>) {
		self.text.update(cx, |input, cx| {
			let Some((at, _)) = mention::typing(input.text()) else {
				return;
			};
			let text = format!("{}@{name} ", &input.text()[..at]);
			let end = text.len();
			input.set_text(text, cx);
			input.set_selection(end..end, cx);
		});
	}
}

impl Render for Composer {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let text = self.text.read(cx).text().clone();
		let conversation = self.conversation.read(cx);
		let names = conversation.names();
		let highlight = HighlightStyle {
			color: Some(scheme.primary.into()),
			font_weight: Some(FontWeight::SEMIBOLD),
			..HighlightStyle::default()
		};
		let highlights = mention::mentions(&text, &names)
			.into_iter()
			.map(|range| (range, highlight.clone()));
		let suggestions = mention::typing(&text).map(|(_, typed)| {
			let members = conversation.members().iter().filter(|person| {
				person
					.first_name()
					.get(..typed.len())
					.is_some_and(|start| start.eq_ignore_ascii_case(typed))
			});
			let chips = members.enumerate().map(|(index, person)| {
				let name = person.first_name();
				InputChip::new(("mention", index), person.name, false)
					.avatar(avatar(person, px(24.), window))
					.on_click(cx.listener(move |composer, _, _, cx| composer.mention(name, cx)))
			});
			div()
				.id("mentions")
				.flex()
				.gap(px(8.))
				.px(px(16.))
				.pb(px(4.))
				.overflow_x_scroll()
				.children(chips)
		});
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
					.highlights(highlights)
					.w_full()
					.type_style(theme.typography.body_large)
					.text_color(scheme.on_surface),
			);
		div()
			.flex()
			.flex_col()
			.pt(px(8.))
			.pb(px(8.))
			.bg(scheme.surface)
			.children(suggestions)
			.child(
				div()
					.flex()
					.items_end()
					.gap(px(4.))
					.px(px(4.))
					.child(
						IconButton::standard("attach", "Attach photos", IMAGE.svg())
							.on_click(cx.listener(|_, _, _, cx| Self::attach(cx))),
					)
					.child(field)
					.child(
						IconButton::filled("send", "Send", SEND.svg().auto_mirrored())
							.disabled(text.trim().is_empty())
							.on_click(cx.listener(|composer, _, _, cx| composer.send(cx))),
					),
			)
	}
}
