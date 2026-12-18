use gpui::android::{RippleElement, StyledExt};
use gpui::components::{Button, Theme, TypeStyleExt};
use gpui::material_symbols::PLAY_ARROW;
use gpui::prelude::*;
use gpui::{Div, Entity, ObjectFit, ReadGlobal, Window, div, img, px, relative, svg};

use crate::catalog::{EpisodeId, Format, ShowId};
use crate::episode_row::{episode_row, queue_button};
use crate::icons;
use crate::root::{Root, heading};
use crate::session::{self, Progress, Session};

const SHOW_CARD_WIDTH: f32 = 240.;

pub(crate) fn content(
	entity: &Entity<Session>, session: &Session, window: &Window, cx: &Context<Root>,
) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let started: Vec<EpisodeId> = EpisodeId::all()
		.filter(|episode| {
			session.current() != Some(*episode)
				&& matches!(session.progress(*episode), Progress::Started { .. })
		})
		.collect();
	let columns = (window.viewport_size().width / px(SHOW_CARD_WIDTH))
		.floor()
		.max(2.);
	let shows = ShowId::all().map(|show| {
		let card = show.show();
		// The image's own size would outweigh a ratio given to it, so a square box holds it.
		let mut cover = div().relative().w_full().child(
			img(card.cover())
				.absolute()
				.size_full()
				.rounded(theme.shapes.extra_large)
				.object_fit(ObjectFit::Cover),
		);
		cover.style().aspect_ratio = Some(1.);
		div().w(relative(1. / columns)).p(px(6.)).child(
			div()
				.id(("show", show.index()))
				.flex()
				.flex_col()
				.gap_y(px(8.))
				.rounded(theme.shapes.large)
				.ripple(scheme.on_surface)
				.on_click(cx.listener(move |root: &mut Root, _, _, cx| root.open_show(show, cx)))
				.child(cover)
				.child(
					div()
						.px(px(8.))
						.pb(px(8.))
						.child(
							div()
								.type_style(theme.typography.title_small)
								.truncate()
								.child(card.title),
						)
						.child(
							div()
								.type_style(theme.typography.body_small)
								.text_color(scheme.on_surface_variant)
								.truncate()
								.child(card.author),
						),
				),
		)
	});
	div()
		.flex()
		.flex_col()
		.gap_y(px(8.))
		.when(!started.is_empty(), |library| {
			library
				.child(heading("Continue", theme))
				.children(started.into_iter().map(|episode| {
					episode_row(
						episode,
						entity,
						session,
						queue_button(episode, entity, session),
						window,
						cx,
					)
				}))
		})
		.child(heading("Your shows", theme))
		.child(div().flex().flex_wrap().px(px(10.)).children(shows))
}

pub(crate) fn show_page(
	show: ShowId, entity: &Entity<Session>, session: &Session, window: &Window, cx: &Context<Root>,
) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let card = show.show();
	let latest = show.episodes().next().expect("every show has an episode");
	let queue_all = {
		let episodes: Vec<EpisodeId> = show.episodes().collect();
		session::command(entity, move |session, _, cx| {
			for &episode in &episodes {
				if !session.is_queued(episode) {
					session.toggle_queued(episode, cx);
				}
			}
		})
	};
	div()
		.flex()
		.flex_col()
		.gap_y(px(16.))
		.child(
			div()
				.flex()
				.flex_col()
				.gap_y(px(16.))
				.px(px(16.))
				.child(header(show, window, cx))
				.child(
					div()
						.type_style(type_scale.body_large)
						.text_color(scheme.on_surface_variant)
						.child(card.description),
				)
				.child(
					div()
						.flex()
						.gap_x(px(8.))
						.child(
							Button::filled("play-latest", "Play latest")
								.icon(PLAY_ARROW.filled())
								.on_click(session::command(entity, move |session, _, cx| {
									session.play(latest, cx);
								})),
						)
						.child(
							Button::tonal("queue-all", "Queue all")
								.icon(svg().path(icons::PLAYLIST_ADD))
								.on_click(queue_all),
						),
				),
		)
		.child(heading("Episodes", theme))
		.child(
			div()
				.flex()
				.flex_col()
				.children(show.episodes().map(|episode| {
					episode_row(
						episode,
						entity,
						session,
						queue_button(episode, entity, session),
						window,
						cx,
					)
				})),
		)
}

fn header(show: ShowId, window: &Window, cx: &Context<Root>) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	let type_scale = &theme.typography;
	let card = show.show();
	let (format, icon) = match card.format {
		Format::Audio => ("Podcast", icons::PODCASTS),
		Format::Video => ("Video series", icons::SMART_DISPLAY),
	};
	div()
		.flex()
		.gap_x(px(16.))
		.items_center()
		.child(
			img(card.cover())
				.size(px(128.))
				.flex_none()
				.rounded(theme.shapes.extra_large)
				.object_fit(ObjectFit::Cover)
				.elevation(px(2.)),
		)
		.child(
			div()
				.flex()
				.flex_col()
				.gap_y(px(8.))
				.min_w(px(0.))
				.child(div().type_style(type_scale.title_medium).child(card.author))
				.child(
					div()
						.flex()
						.items_center()
						.gap_x(px(6.))
						.type_style(type_scale.label_large)
						.text_color(scheme.on_surface_variant)
						.child(
							svg()
								.path(icon)
								.size(px(18.))
								.text_color(scheme.on_surface_variant),
						)
						.child(format!("{format} · {} episodes", show.episodes().count())),
				),
		)
}
