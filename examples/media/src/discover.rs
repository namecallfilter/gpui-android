use gpui::android::{AccessibleElement, RippleElement, Role};
use gpui::components::{Carousel, FilterChip, Theme};
use gpui::material_symbols::{PODCASTS, SMART_DISPLAY};
use gpui::prelude::*;
use gpui::{Div, Entity, ObjectFit, ReadGlobal, Stateful, Window, black, div, img, px, white};

use crate::catalog::{EpisodeId, Format, ShowId};
use crate::episode_row::{episode_row, queue_button};
use crate::root::{Root, heading};
use crate::session::Session;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Filter {
	#[default]
	All,
	Podcasts,
	Videos,
}

impl Filter {
	const ALL: [Self; 3] = [Self::All, Self::Podcasts, Self::Videos];

	fn label(self) -> &'static str {
		match self {
			Self::All => "All",
			Self::Podcasts => "Podcasts",
			Self::Videos => "Videos",
		}
	}

	fn admits(self, format: Format) -> bool {
		match self {
			Self::All => true,
			Self::Podcasts => format == Format::Audio,
			Self::Videos => format == Format::Video,
		}
	}
}

pub(crate) fn content(
	filter: Filter, entity: &Entity<Session>, session: &Session, window: &Window,
	cx: &Context<Root>,
) -> Div {
	let theme = Theme::global(cx);
	let chips = Filter::ALL.map(|chip| {
		FilterChip::new(chip.label(), chip.label(), chip == filter)
			.on_click(cx.listener(move |root: &mut Root, _, _, cx| root.set_filter(chip, cx)))
	});
	let episodes = EpisodeId::all()
		.filter(|episode| filter.admits(episode.show().format))
		.map(|episode| {
			episode_row(
				episode,
				entity,
				session,
				queue_button(episode, entity, session),
				window,
				cx,
			)
		});
	div()
		.flex()
		.flex_col()
		.gap_y(px(8.))
		.child(heading("Featured shows", theme))
		.child(
			div().px(px(16.)).child(
				Carousel::multi_browse("featured", px(200.))
					.item_spacing(px(8.))
					.h(px(220.))
					.children(ShowId::all().map(|show| featured(show, cx))),
			),
		)
		.child(heading("New episodes", theme).mt(px(16.)))
		.child(div().flex().gap_x(px(8.)).px(px(16.)).children(chips))
		.child(div().flex().flex_col().children(episodes))
}

fn featured(show: ShowId, cx: &Context<Root>) -> Stateful<Div> {
	let icon = match show.show().format {
		Format::Audio => PODCASTS,
		Format::Video => SMART_DISPLAY,
	};
	// The carousel shows the middle of an item as it shrinks, so the item carries nothing that a
	// medium or small item would cut: the show's art, and in its middle what the show is.
	div()
		.id(("featured", show.index()))
		.relative()
		.size_full()
		.flex()
		.items_end()
		.justify_center()
		.pb(px(16.))
		.ripple(white())
		.accessibility(|accessibility| accessibility.label(show.show().title).role(Role::Button))
		.on_click(cx.listener(move |root: &mut Root, _, _, cx| root.open_show(show, cx)))
		.child(
			img(show.show().cover())
				.absolute()
				.top_0()
				.left_0()
				.size_full()
				.object_fit(ObjectFit::Cover),
		)
		.child(
			div()
				.size(px(40.))
				.flex()
				.items_center()
				.justify_center()
				.rounded_full()
				.bg(black().opacity(0.45))
				.child(icon.svg().size(px(24.)).text_color(white())),
		)
}
