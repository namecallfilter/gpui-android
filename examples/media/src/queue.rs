use gpui::android::RippleElement;
use gpui::components::{IconButton, Theme, TypeStyleExt};
use gpui::material_symbols::{CLOSE, PAUSE, PLAY_ARROW};
use gpui::prelude::*;
use gpui::{Div, Entity, ObjectFit, ReadGlobal, Stateful, Window, div, img, px, svg};

use crate::catalog::EpisodeId;
use crate::episode_row::episode_row;
use crate::icons;
use crate::root::{Root, heading};
use crate::session::{self, Session};

pub(crate) fn content(
	entity: &Entity<Session>, session: &Session, window: &Window, cx: &Context<Root>,
) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let now_playing = session
		.current()
		.map(|episode| now_playing(episode, entity, session, window, cx));
	let up_next: Div = if session.queue().is_empty() {
		div()
			.flex()
			.flex_col()
			.items_center()
			.gap_y(px(12.))
			.px(px(32.))
			.py(px(48.))
			.text_center()
			.child(
				svg()
					.path(icons::QUEUE_MUSIC)
					.size(px(56.))
					.text_color(scheme.primary),
			)
			.child(
				div()
					.type_style(type_scale.title_large)
					.child("Nothing up next"),
			)
			.child(
				div()
					.type_style(type_scale.body_medium)
					.text_color(scheme.on_surface_variant)
					.child("Add episodes with their queue button, and they play after this one."),
			)
	} else {
		div()
			.flex()
			.flex_col()
			.children(session.queue().iter().map(|&episode| {
				let remove =
					IconButton::standard(("remove", episode.index()), "Remove", CLOSE.svg())
						.on_click(session::command(entity, move |session, _, cx| {
							session.toggle_queued(episode, cx);
						}));
				episode_row(episode, entity, session, remove, window, cx)
			}))
	};
	div()
		.flex()
		.flex_col()
		.gap_y(px(8.))
		.children(now_playing)
		.child(heading("Up next", theme).mt(px(8.)))
		.child(up_next)
}

fn now_playing(
	episode: EpisodeId, entity: &Entity<Session>, session: &Session, window: &Window,
	cx: &Context<Root>,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let (label, icon) = if session.is_playing() {
		("Pause", PAUSE)
	} else {
		("Play", PLAY_ARROW)
	};
	div()
		.id("queue-now-playing")
		.mx(px(16.))
		.p(px(12.))
		.flex()
		.items_center()
		.gap_x(px(16.))
		.rounded(theme.shapes.extra_large)
		.bg(scheme.secondary_container)
		.text_color(scheme.on_secondary_container)
		.ripple(scheme.on_secondary_container)
		.on_click(cx.listener(|root: &mut Root, _, _, cx| root.expand_player(cx)))
		.child(
			img(episode.show().cover())
				.size(px(88.))
				.flex_none()
				.rounded(theme.shapes.large)
				.object_fit(ObjectFit::Cover),
		)
		.child(
			div()
				.flex()
				.flex_col()
				.flex_1()
				.min_w(px(0.))
				.gap_y(px(2.))
				.child(
					div()
						.type_style(type_scale.label_medium)
						.child(if session.is_playing() {
							"Now playing"
						} else {
							"Paused"
						}),
				)
				.child(
					div()
						.type_style(type_scale.title_medium_emphasized)
						.line_clamp(2)
						.child(episode.episode().title),
				)
				.child(
					div()
						.type_style(type_scale.body_medium)
						.truncate()
						.child(episode.show().title),
				),
		)
		.child(
			IconButton::filled("queue-play", label, icon.filled()).on_click(session::command(
				entity,
				|session, _, cx| {
					session.toggle_playing(cx);
				},
			)),
		)
}
