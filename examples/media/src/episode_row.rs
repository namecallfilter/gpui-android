use gpui::android::{AccessibleElement, RippleElement};
use gpui::components::{IconButton, Theme, TypeStyleExt};
use gpui::material_symbols::{CHECK, PLAY_ARROW};
use gpui::prelude::*;
use gpui::{
	App, Div, Entity, ObjectFit, ReadGlobal, Stateful, Window, black, div, img, px, relative, svg,
	white,
};

use crate::catalog::{EpisodeId, Format, length_label};
use crate::icons;
use crate::session::{self, Progress, Session};

pub(crate) fn episode_row(
	episode: EpisodeId, entity: &Entity<Session>, session: &Session, trailing: IconButton,
	window: &Window, cx: &App,
) -> Stateful<Div> {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let show = episode.show();
	let index = episode.index();
	let cover = div()
		.relative()
		.flex_none()
		.size(px(72.))
		.rounded(theme.shapes.medium)
		.overflow_hidden()
		.child(img(show.cover()).size_full().object_fit(ObjectFit::Cover))
		.when(session.current() == Some(episode), |cover| {
			cover.child(
				div()
					.absolute()
					.inset_0()
					.flex()
					.items_center()
					.justify_center()
					.bg(black().opacity(0.45))
					.child(
						svg()
							.path(icons::GRAPHIC_EQ)
							.size(px(32.))
							.text_color(white()),
					),
			)
		});
	let meta = div()
		.flex()
		.items_center()
		.gap_x(px(8.))
		.mt(px(4.))
		.type_style(type_scale.label_medium)
		.text_color(scheme.on_surface_variant)
		.child(pill(episode, session, window, cx))
		.child(episode.episode().published)
		.when(show.format == Format::Video, |meta| {
			meta.child(
				svg()
					.path(icons::SMART_DISPLAY)
					.size(px(16.))
					.text_color(scheme.on_surface_variant),
			)
		});
	div()
		.id(("episode", index))
		.test_tag(format!("episode-{index}"))
		.flex()
		.items_center()
		.gap_x(px(16.))
		.pl(px(16.))
		.pr(px(4.))
		.py(px(10.))
		.ripple(scheme.on_surface)
		.on_click(session::command(entity, move |session, _, cx| {
			session.play(episode, cx);
		}))
		.child(cover)
		.child(
			div()
				.flex()
				.flex_col()
				.flex_1()
				.min_w(px(0.))
				.child(
					div()
						.type_style(type_scale.label_large)
						.text_color(scheme.primary)
						.truncate()
						.child(show.title),
				)
				.child(
					div()
						.type_style(type_scale.title_medium)
						.line_clamp(2)
						.child(episode.episode().title),
				)
				.child(meta),
		)
		.child(trailing)
}

pub(crate) fn queue_button(
	episode: EpisodeId, entity: &Entity<Session>, session: &Session,
) -> IconButton {
	let (label, icon) = if session.is_queued(episode) {
		("Remove from queue", icons::PLAYLIST_ADD_CHECK)
	} else {
		("Add to queue", icons::PLAYLIST_ADD)
	};
	IconButton::standard(("queue", episode.index()), label, svg().path(icon))
		.disabled(session.current() == Some(episode))
		.on_click(session::command(entity, move |session, _, cx| {
			session.toggle_queued(episode, cx);
		}))
}

fn pill(episode: EpisodeId, session: &Session, window: &Window, cx: &App) -> Div {
	let scheme = Theme::global(cx).colors.scheme(window);
	let length = length_label(episode.episode().length);
	let playing = session.current() == Some(episode) && session.is_playing();
	let (icon, text, started) = match (playing, session.progress(episode)) {
		(true, _) => (svg().path(icons::GRAPHIC_EQ), "Playing".to_owned(), None),
		(false, Progress::Played) => (CHECK.svg(), "Played".to_owned(), None),
		(false, Progress::Started { position, duration }) => (
			PLAY_ARROW.filled(),
			length,
			Some(position.as_secs_f32() / duration.as_secs_f32().max(f32::EPSILON)),
		),
		(false, Progress::New) => (PLAY_ARROW.filled(), length, None),
	};
	div()
		.flex()
		.flex_none()
		.items_center()
		.gap_x(px(4.))
		.h(px(24.))
		.pl(px(6.))
		.pr(px(10.))
		.rounded_full()
		.bg(scheme.secondary_container)
		.text_color(scheme.on_secondary_container)
		.child(icon.size(px(16.)).text_color(scheme.on_secondary_container))
		.children(started.map(|fraction| {
			div()
				.w(px(28.))
				.h(px(4.))
				.rounded_full()
				.bg(scheme.outline_variant)
				.child(
					div()
						.h_full()
						.w(relative(fraction.clamp(0., 1.)))
						.rounded_full()
						.bg(scheme.primary),
				)
		}))
		.child(text)
}
