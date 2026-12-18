use std::time::Duration;

use gpui::android::{
	AccessibleElement, AppExt, BackHandlingElement, Bound, Corner, Drag, DragBound, DragEnded,
	DrivenElement, DrivenValue, Edge, NativeView, RippleElement, Role, SafeAreaElement,
	ScreenOrientation, Sides, StyledExt, WindowExt, radial_gradient,
};
use gpui::components::{
	AssistChip, ButtonSize, ConnectedButtonGroup, FilterChip, IconButton, Slider, Theme,
	ToggleButton, TypeStyleExt,
};
use gpui::material_symbols::{
	FULLSCREEN, FULLSCREEN_EXIT, KEYBOARD_ARROW_DOWN, PAUSE, PLAY_ARROW, SKIP_NEXT, SKIP_PREVIOUS,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Axis, Div, Entity, Hsla, ObjectFit, Pixels, ReadGlobal, Stateful,
	Subscription, Task, Window, black, div, img, linear_color_stop, linear_gradient, point, px,
	relative, rgb, svg, transparent_black, white,
};
use gpui_android_video::Player;

use crate::catalog::{EpisodeId, Format, Show, VIDEO_RATIO};
use crate::icons;
use crate::session::{self, SKIP_BACK, SKIP_FORWARD, Session, Speed};

pub(crate) const NAVIGATION_BAR_HEIGHT: f32 = 64.;
const MINI_PLAYER_HEIGHT: f32 = 64.;
const MINI_PLAYER_MARGIN: f32 = 8.;
const MINI_PLAYER_CORNER: f32 = 16.;

// Match Compose sheet fling velocity (dp/s) and positional (dp) thresholds.
const VELOCITY_THRESHOLD: f32 = 125.;
const POSITIONAL_THRESHOLD: f32 = 56.;

const TICK: Duration = Duration::from_millis(500);

pub(crate) fn docked_height(window: &Window) -> Pixels {
	px(NAVIGATION_BAR_HEIGHT + MINI_PLAYER_HEIGHT + 2. * MINI_PLAYER_MARGIN)
		+ window.safe_area_insets().bottom
}

pub(crate) struct NowPlaying {
	session: Entity<Session>,
	sheet: Entity<DrivenValue>,
	expanded: bool,
	ticker: Option<Task<()>>,
	_subscriptions: [Subscription; 2],
}

impl NowPlaying {
	pub(crate) fn new(
		session: Entity<Session>, sheet: Entity<DrivenValue>, cx: &mut Context<Self>,
	) -> Self {
		let subscriptions = [
			cx.observe(&session, |now_playing, session, cx| {
				let playing = session.read(cx).is_playing();
				now_playing.tick(playing, cx);
				cx.notify();
			}),
			cx.subscribe(&sheet, |now_playing, _, ended: &DragEnded, cx| {
				now_playing.expanded = ended.number() > 0.5;
				cx.notify();
			}),
		];
		Self {
			session,
			sheet,
			expanded: false,
			ticker: None,
			_subscriptions: subscriptions,
		}
	}

	pub(crate) fn expand(&mut self, cx: &mut Context<Self>) {
		self.move_sheet(true, cx);
	}

	fn collapse(&mut self, cx: &mut Context<Self>) {
		self.move_sheet(false, cx);
	}

	fn move_sheet(&mut self, expanded: bool, cx: &mut Context<Self>) {
		self.expanded = expanded;
		let spring = Theme::global(cx).motion.default_spatial;
		self.sheet.update(cx, |sheet, cx| {
			sheet
				.animate_to(if expanded { 1. } else { 0. }, spring, cx)
				.detach();
		});
		cx.notify();
	}

	fn tick(&mut self, playing: bool, cx: &mut Context<Self>) {
		if !playing {
			self.ticker = None;
		} else if self.ticker.is_none() {
			let timers = cx.background_executor().clone();
			self.ticker = Some(cx.spawn(async move |now_playing, cx| {
				loop {
					timers.timer(TICK).await;
					if now_playing.update(cx, |_, cx| cx.notify()).is_err() {
						break;
					}
				}
			}));
		}
	}

	fn toggle_fullscreen(window: &mut Window, cx: &mut App) {
		window.toggle_fullscreen();
		cx.set_screen_orientation(
			window
				.is_fullscreen()
				.then_some(ScreenOrientation::Landscape),
		);
		cx.refresh_windows();
	}

	fn sheet(
		&self, episode: EpisodeId, session: &Session, window: &Window, cx: &Context<Self>,
	) -> Div {
		let scheme = Theme::global(cx).colors.scheme(window);
		let height = window.viewport_size().height;
		let docked = height - docked_height(window) + px(MINI_PLAYER_MARGIN);
		if docked <= px(0.) {
			// The host has yet to lay the window out.
			return div();
		}
		let sheet = &self.sheet;
		let corner =
			|corner| Bound::corner_radius(corner, [(0., px(MINI_PLAYER_CORNER)), (1., px(0.))]);
		let margin = |edge| Bound::margin(edge, [(0., px(MINI_PLAYER_MARGIN)), (1., px(0.))]);
		let drag = Drag::new(Axis::Vertical, sheet)
			.travel(-docked)
			.snap_points([0., 1.])
			.velocity_threshold(VELOCITY_THRESHOLD)
			.positional_threshold(px(POSITIONAL_THRESHOLD))
			.scrolls_content_at(DragBound::End);
		let card = div()
			.id("now-playing")
			.test_tag("now-playing")
			.relative()
			.overflow_hidden()
			.occlude()
			.elevation(px(3.))
			.bind(
				sheet,
				Bound::height([(0., px(MINI_PLAYER_HEIGHT)), (1., height)]),
			)
			.bind(sheet, margin(Edge::Left))
			.bind(sheet, margin(Edge::Right))
			.bind(sheet, corner(Corner::TopLeft))
			.bind(sheet, corner(Corner::TopRight))
			.bind(sheet, corner(Corner::BottomLeft))
			.bind(sheet, corner(Corner::BottomRight))
			.bind(
				sheet,
				Bound::background([(0., scheme.surface_container_highest), (1., scheme.surface)]),
			)
			.drag(drag)
			.when(self.expanded, |card| {
				card.on_back(cx.listener(|now_playing, _, _, cx| now_playing.collapse(cx)))
			})
			.child(backdrop(
				episode.show(),
				height,
				sheet,
				scheme.surface.into(),
			))
			.child(self.mini_player(episode, session, window, cx))
			.child(self.expanded(episode, session, height, window, cx));
		div()
			.absolute()
			.top_0()
			.left_0()
			.w_full()
			.flex()
			.flex_col()
			.bind(sheet, Bound::translate_y([(0., docked), (1., px(0.))]))
			.child(card)
	}

	fn mini_player(
		&self, episode: EpisodeId, session: &Session, window: &Window, cx: &Context<Self>,
	) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let progress = progress(session);
		div()
			.id("mini-player")
			.test_tag("mini-player")
			.absolute()
			.top_0()
			.left_0()
			.w_full()
			.h(px(MINI_PLAYER_HEIGHT))
			.flex()
			.items_center()
			.gap_x(px(12.))
			.pl(px(8.))
			.pr(px(4.))
			.safe_area_padding_at(Sides::LEFT | Sides::RIGHT)
			.ripple(scheme.on_surface)
			.bind(&self.sheet, Bound::opacity([(0., 1.), (0.3, 0.)]))
			.bind(&self.sheet, Bound::hidden_at(1.))
			.on_click(cx.listener(|now_playing, _, _, cx| now_playing.expand(cx)))
			.child(
				img(episode.show().cover())
					.size(px(48.))
					.flex_none()
					.rounded(theme.shapes.small)
					.object_fit(ObjectFit::Cover),
			)
			.child(
				div()
					.flex()
					.flex_col()
					.flex_1()
					.min_w(px(0.))
					.child(
						div()
							.type_style(type_scale.title_small)
							.truncate()
							.child(episode.episode().title),
					)
					.child(
						div()
							.type_style(type_scale.body_small)
							.text_color(scheme.on_surface_variant)
							.truncate()
							.child(episode.show().title),
					),
			)
			.child(play_button(
				&self.session,
				session,
				"mini-play",
				ButtonSize::Small,
			))
			.child(
				IconButton::standard("mini-next", "Next episode", SKIP_NEXT.svg())
					.disabled(session.queue().is_empty())
					.on_click(session::command(&self.session, |session, _, cx| {
						session.next(cx);
					})),
			)
			.child(
				div()
					.absolute()
					.bottom_0()
					.left(px(MINI_PLAYER_CORNER))
					.right(px(MINI_PLAYER_CORNER))
					.h(px(2.))
					.rounded_full()
					.bg(scheme.outline_variant)
					.child(
						div()
							.h_full()
							.w(relative(progress))
							.rounded_full()
							.bg(scheme.primary),
					),
			)
	}

	fn expanded(
		&self, episode: EpisodeId, session: &Session, height: Pixels, window: &Window,
		cx: &Context<Self>,
	) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let show = episode.show();
		let title = div()
			.flex()
			.flex_col()
			.items_center()
			.gap_y(px(4.))
			.text_center()
			.child(
				div()
					.type_style(type_scale.headline_small_emphasized)
					.line_clamp(2)
					.child(episode.episode().title),
			)
			.child(
				div()
					.type_style(type_scale.body_medium)
					.text_color(scheme.on_surface_variant)
					.child(format!("{} · {}", show.title, show.author)),
			);
		div()
			.id("now-playing-content")
			.absolute()
			.top_0()
			.left_0()
			.w_full()
			.h(height)
			.overflow_y_scroll()
			.bind(&self.sheet, Bound::opacity([(0.25, 0.), (0.85, 1.)]))
			.bind(&self.sheet, Bound::hidden_at(0.))
			.child(
				div()
					.flex()
					.flex_col()
					.gap_y(px(24.))
					.min_h_full()
					.justify_between()
					.safe_area_padding()
					.px(px(24.))
					.pb(px(24.))
					.child(Self::header(show, window, cx).mx(px(-12.)))
					.child(self.media(episode, session, theme))
					.child(title)
					.child(self.scrubber(session, window, cx))
					.child(self.transport(session, window, cx))
					.child(
						div()
							.flex()
							.justify_center()
							.child(speeds(&self.session, session.speed())),
					),
			)
	}

	fn media(&self, episode: EpisodeId, session: &Session, theme: &Theme) -> AnyElement {
		let show = episode.show();
		match (show.format, session.player()) {
			(Format::Video, Some(player)) => div()
				.flex()
				.flex_col()
				.gap_y(px(12.))
				.child(
					video(player)
						.w_full()
						.rounded(theme.shapes.large)
						.bg(black()),
				)
				.child(self.video_controls(session))
				.into_any_element(),
			_ => div()
				.flex()
				.justify_center()
				.child(
					img(show.cover())
						.size(px(296.))
						.rounded(theme.shapes.extra_large)
						.object_fit(ObjectFit::Cover)
						.elevation(px(6.)),
				)
				.into_any_element(),
		}
	}

	fn header(show: &Show, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		div()
			.flex()
			.items_center()
			.child(
				IconButton::standard("collapse", "Close player", KEYBOARD_ARROW_DOWN.svg())
					.on_click(cx.listener(|now_playing, _, _, cx| now_playing.collapse(cx))),
			)
			.child(
				div()
					.flex_1()
					.min_w(px(0.))
					.flex()
					.flex_col()
					.items_center()
					.child(
						div()
							.type_style(type_scale.label_small)
							.text_color(scheme.on_surface_variant)
							.child("NOW PLAYING"),
					)
					.child(
						div()
							.type_style(type_scale.title_small)
							.truncate()
							.child(show.title),
					),
			)
			// Balances the button at the start, so the title is in the middle.
			.child(div().size(px(48.)).flex_none())
	}

	fn scrubber(&self, session: &Session, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let position = session.position();
		let left = session
			.duration()
			.map_or(Duration::ZERO, |duration| duration.saturating_sub(position));
		div().flex().flex_col().child(self.slider(session)).child(
			div()
				.flex()
				.justify_between()
				.px(px(4.))
				.type_style(theme.typography.label_medium)
				.text_color(scheme.on_surface_variant)
				.child(clock(position))
				.child(format!("-{}", clock(left))),
		)
	}

	fn transport(&self, session: &Session, window: &Window, cx: &Context<Self>) -> Div {
		let entity = &self.session;
		let theme = Theme::global(cx);
		let color = theme.colors.scheme(window).on_surface_variant;
		div()
			.flex()
			.items_center()
			.justify_between()
			.child(
				IconButton::standard("previous", "Previous episode", SKIP_PREVIOUS.svg())
					.button_size(ButtonSize::Medium)
					.on_click(session::command(entity, |session, _, cx| {
						session.previous(cx);
					})),
			)
			.child(Skip::Back.button(entity, color, theme))
			.child(play_button(entity, session, "play", ButtonSize::Large))
			.child(Skip::Forward.button(entity, color, theme))
			.child(
				IconButton::standard("next", "Next episode", SKIP_NEXT.svg())
					.button_size(ButtonSize::Medium)
					.disabled(session.queue().is_empty())
					.on_click(session::command(entity, |session, _, cx| session.next(cx))),
			)
	}

	fn video_controls(&self, session: &Session) -> Div {
		div()
			.flex()
			.flex_wrap()
			.justify_center()
			.gap(px(8.))
			.child(
				AssistChip::new("fullscreen", "Full screen")
					.leading_icon(FULLSCREEN.svg())
					.on_click(|_, window, cx| Self::toggle_fullscreen(window, cx)),
			)
			.child(
				AssistChip::new("picture-in-picture", "Pop out")
					.leading_icon(svg().path(icons::PICTURE_IN_PICTURE))
					.on_click(session::command(&self.session, |session, _, cx| {
						session.enter_picture_in_picture(cx);
					})),
			)
			.child(
				FilterChip::new(
					"picture-in-picture-on-leave",
					"Pop out on leave",
					session.picture_in_picture_on_leave(),
				)
				.on_click(session::command(&self.session, |session, _, cx| {
					let on_leave = !session.picture_in_picture_on_leave();
					session.set_picture_in_picture_on_leave(on_leave, cx);
				})),
			)
	}

	fn fullscreen(
		&self, episode: EpisodeId, session: &Session, window: &Window, cx: &Context<Self>,
	) -> Stateful<Div> {
		let theme = Theme::global(cx);
		let viewport = window.viewport_size();
		let media: AnyElement = match (episode.show().format, session.player()) {
			(Format::Video, Some(player)) => fitted(
				video(player),
				viewport.width / viewport.height > VIDEO_RATIO,
			)
			.into_any_element(),
			_ => img(episode.show().cover())
				.size(px(240.))
				.rounded(theme.shapes.extra_large)
				.into_any_element(),
		};
		let controls = div()
			.absolute()
			.bottom_0()
			.left_0()
			.w_full()
			.flex()
			.items_center()
			.gap_x(px(12.))
			.safe_area_padding()
			.px(px(16.))
			.pt(px(32.))
			.pb(px(8.))
			.bg(linear_gradient(
				180.,
				linear_color_stop(transparent_black(), 0.),
				linear_color_stop(black().opacity(0.75), 1.),
			))
			.text_color(white())
			.type_style(theme.typography.label_large)
			.child(play_button(
				&self.session,
				session,
				"fullscreen-play",
				ButtonSize::Small,
			))
			.child(clock(session.position()))
			.child(div().flex_1().child(self.slider(session)))
			.child(clock(session.duration().unwrap_or_default()))
			.child(
				IconButton::tonal("exit-fullscreen", "Exit full screen", FULLSCREEN_EXIT.svg())
					.on_click(|_, window, cx| Self::toggle_fullscreen(window, cx)),
			);
		div()
			.id("fullscreen")
			.relative()
			.size_full()
			.flex()
			.items_center()
			.justify_center()
			.bg(black())
			.on_back(|_, window, cx| Self::toggle_fullscreen(window, cx))
			.child(media)
			.child(controls)
	}

	fn slider(&self, session: &Session) -> Slider {
		let slider = Slider::new("scrubber", "Position", progress(session));
		match session.duration() {
			Some(duration) => slider.on_change(session::command(
				&self.session,
				move |session, fraction: &f32, cx| {
					session.seek_to(duration.mul_f32(fraction.clamp(0., 1.)), cx);
				},
			)),
			None => slider.disabled(true),
		}
	}
}

impl Render for NowPlaying {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let session = self.session.read(cx);
		let Some(episode) = session.current() else {
			return div().into_any_element();
		};
		if session.in_picture_in_picture() {
			let media = match (episode.show().format, session.player()) {
				(Format::Video, Some(player)) => video(player).w_full().into_any_element(),
				_ => img(episode.show().cover())
					.size_full()
					.object_fit(ObjectFit::Cover)
					.into_any_element(),
			};
			return div()
				.size_full()
				.flex()
				.items_center()
				.bg(black())
				.child(media)
				.into_any_element();
		}
		if window.is_fullscreen() {
			return self
				.fullscreen(episode, session, window, cx)
				.into_any_element();
		}
		self.sheet(episode, session, window, cx).into_any_element()
	}
}

fn backdrop(show: &Show, height: Pixels, sheet: &Entity<DrivenValue>, surface: Hsla) -> Div {
	let accent = Hsla::from(rgb(show.accent));
	div()
		.absolute()
		.top_0()
		.left_0()
		.w_full()
		.h(height)
		.bind(sheet, Bound::opacity([(0.2, 0.), (0.8, 1.)]))
		.bind(sheet, Bound::hidden_at(0.))
		.child(
			img(show.cover())
				.absolute()
				.top_0()
				.left_0()
				.w_full()
				.h(relative(0.7))
				.object_fit(ObjectFit::Cover)
				.scale(1.2)
				.blur(px(56.))
				.opacity(0.9),
		)
		.child(
			div()
				.absolute()
				.top_0()
				.left_0()
				.size_full()
				.bg(radial_gradient(
					point(0.5, 0.),
					0.9,
					linear_color_stop(accent.opacity(0.55), 0.),
					linear_color_stop(accent.opacity(0.), 1.),
				)),
		)
		.child(
			div()
				.absolute()
				.top_0()
				.left_0()
				.size_full()
				.bg(linear_gradient(
					180.,
					linear_color_stop(surface.opacity(0.2), 0.),
					linear_color_stop(surface, 0.72),
				)),
		)
}

fn video(player: Player) -> NativeView {
	let mut video = player.view();
	video.style().aspect_ratio = Some(VIDEO_RATIO);
	video
}

fn fitted(video: NativeView, wider: bool) -> NativeView {
	if wider {
		video.h_full()
	} else {
		video.w_full()
	}
}

fn progress(session: &Session) -> f32 {
	session.duration().map_or(0., |duration| {
		session.position().as_secs_f32() / duration.as_secs_f32().max(f32::EPSILON)
	})
}

fn play_button(
	entity: &Entity<Session>, session: &Session, id: &'static str, size: ButtonSize,
) -> IconButton {
	let (label, icon) = if session.is_playing() {
		("Pause", PAUSE)
	} else {
		("Play", PLAY_ARROW)
	};
	IconButton::filled(id, label, icon.filled())
		.button_size(size)
		.on_click(session::command(entity, |session, _, cx| {
			session.toggle_playing(cx);
		}))
}

#[derive(Debug, Clone, Copy)]
enum Skip {
	Back,
	Forward,
}

impl Skip {
	fn button(
		self, entity: &Entity<Session>, color: impl Into<Hsla>, theme: &Theme,
	) -> Stateful<Div> {
		let color = color.into();
		let (id, by, arrow) = match self {
			Self::Back => ("skip-back", SKIP_BACK, svg().path(icons::REPLAY)),
			Self::Forward => (
				"skip-forward",
				SKIP_FORWARD,
				svg().path(icons::REPLAY).scale_x(-1.),
			),
		};
		let seconds = by.as_secs();
		let label = match self {
			Self::Back => format!("Back {seconds} seconds"),
			Self::Forward => format!("Forward {seconds} seconds"),
		};
		div()
			.id(id)
			.relative()
			.size(px(56.))
			.flex()
			.items_center()
			.justify_center()
			.rounded_full()
			.ripple(color)
			.accessibility(|accessibility| accessibility.label(label).role(Role::Button))
			.on_click(session::command(entity, move |session, _, cx| match self {
				Self::Back => session.skip_back(cx),
				Self::Forward => session.skip_forward(cx),
			}))
			.child(arrow.size(px(36.)).text_color(color))
			.child(
				div()
					.absolute()
					.inset_0()
					.flex()
					.items_center()
					.justify_center()
					.pt(px(3.))
					.text_color(color)
					.type_style(theme.typography.label_small_emphasized)
					.child(seconds.to_string()),
			)
	}
}

fn speeds(entity: &Entity<Session>, chosen: Speed) -> ConnectedButtonGroup {
	ConnectedButtonGroup::new().buttons(Speed::ALL.map(|speed| {
		ToggleButton::tonal(speed.label(), speed.label(), speed == chosen).on_change(
			session::command(entity, move |session, _, cx| session.set_speed(speed, cx)),
		)
	}))
}

fn clock(duration: Duration) -> String {
	let seconds = duration.as_secs();
	let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
	if hours > 0 {
		format!("{hours}:{minutes:02}:{seconds:02}")
	} else {
		format!("{minutes}:{seconds:02}")
	}
}
