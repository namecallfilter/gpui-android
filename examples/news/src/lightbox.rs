use gpui::android::{
	AccessibleElement, Animated, BackHandlingElement, Bound, DoubleTapEvent, Drag, DragEnded,
	DrivenElement, DrivenValue, GestureElement, Pinch, SafeAreaElement, Sides, Timing,
	TransitionElement,
};
use gpui::components::{IconButton, Theme, TypeStyleExt};
use gpui::material_symbols::CLOSE;
use gpui::prelude::*;
use gpui::{
	App, Axis, Context, Entity, EventEmitter, ObjectFit, ReadGlobal, Subscription, Window, black,
	div, px, white,
};

use crate::article::Article;
use crate::cards;

const MAX_SCALE: f32 = 5.;
const DOUBLE_TAP_SCALE: f32 = 2.5;
const PAN: f32 = 4000.;
const DISMISS: f32 = 160.;

fn animate(value: &Entity<DrivenValue>, to: f32, cx: &mut App) {
	value
		.update(cx, |value, cx| {
			value.animate_to(to, Timing::spring(800., 0.85), cx)
		})
		.detach();
}

/// The lightbox asks the app to close it.
#[derive(Debug, Clone, Copy)]
pub struct Close;

pub struct Lightbox {
	article: &'static Article,
	scale: Entity<DrivenValue>,
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
	_ended: Subscription,
}

impl EventEmitter<Close> for Lightbox {}

impl Lightbox {
	pub fn new(article: &'static Article, window: &mut Window, cx: &mut Context<Self>) -> Self {
		let free = |number, cx: &mut Context<Self>| cx.new(|cx| DrivenValue::free(number, cx));
		let (scale, x, y) = (free(1., cx), free(0., cx), free(0., cx));
		// A pinch and a drag end with the vertical pan, after the scale and the horizontal pan.
		let ended = cx.subscribe_in(&y, window, |lightbox, _, _: &DragEnded, window, cx| {
			lightbox.settle(window, cx);
		});
		Self {
			article,
			scale,
			x,
			y,
			_ended: ended,
		}
	}

	fn settle(&mut self, window: &Window, cx: &mut Context<Self>) {
		let scale = self.scale.read(cx).number();
		let (x, y) = (self.x.read(cx).number(), self.y.read(cx).number());
		if scale <= 1. && y.abs() > DISMISS {
			cx.emit(Close);
			return;
		}
		let window = window.viewport_size();
		let (width, height) = (f32::from(window.width), f32::from(window.height));
		let (fitted_width, fitted_height) = if width / height < cards::ASPECT {
			(width, width / cards::ASPECT)
		} else {
			(height * cards::ASPECT, height)
		};
		let reach = |fitted: f32, room: f32| ((scale * fitted - room) / 2.).max(0.);
		let (reach_x, reach_y) = (reach(fitted_width, width), reach(fitted_height, height));
		animate(&self.x, x.clamp(-reach_x, reach_x), cx);
		animate(&self.y, y.clamp(-reach_y, reach_y), cx);
	}

	fn toggle_zoom(&mut self, cx: &mut Context<Self>) {
		let zoomed = self.scale.read(cx).number() > 1.;
		let scale = if zoomed { 1. } else { DOUBLE_TAP_SCALE };
		animate(&self.scale, scale, cx);
		animate(&self.x, 0., cx);
		animate(&self.y, 0., cx);
	}
}

impl Render for Lightbox {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let Self { scale, x, y, .. } = self;
		let along = |axis, value| {
			Drag::new(axis, value)
				.bounds(-PAN..=PAN)
				.travel(px(2. * PAN))
		};
		let picture = cards::picture(self.article, &scheme)
			.size_full()
			.object_fit(ObjectFit::Contain)
			.bind(scale, Bound::scale_x([(1., 1.), (MAX_SCALE, MAX_SCALE)]))
			.bind(scale, Bound::scale_y([(1., 1.), (MAX_SCALE, MAX_SCALE)]))
			.bind(x, Bound::translate_x([(-PAN, px(-PAN)), (PAN, px(PAN))]))
			.bind(y, Bound::translate_y([(-PAN, px(-PAN)), (PAN, px(PAN))]));
		div()
			.id("lightbox")
			.test_tag("lightbox")
			.absolute()
			.inset_0()
			.occlude()
			.bg(black())
			.text_color(white())
			.transition(Animated::Opacity, crate::fade_in())
			.entrance(|style| style.opacity(0.))
			.on_back(cx.listener(|_, _, _, cx| cx.emit(Close)))
			.child(
				div()
					.id("stage")
					.size_full()
					.overflow_hidden()
					.pinch(Pinch::new().scale(scale, 1.0..=MAX_SCALE).pan(x, y))
					.drag(along(Axis::Horizontal, x).across(along(Axis::Vertical, y)))
					.on_double_tap(cx.listener(|lightbox, _: &DoubleTapEvent, _, cx| {
						lightbox.toggle_zoom(cx);
					}))
					.child(picture),
			)
			.child(
				div()
					.absolute()
					.top_0()
					.left_0()
					.safe_area_padding_at(Sides::TOP | Sides::LEFT)
					.p(px(4.))
					.child(
						IconButton::tonal("close", "Close", CLOSE.svg())
							.on_click(cx.listener(|_, _, _, cx| cx.emit(Close))),
					),
			)
			.child(
				div()
					.absolute()
					.left_0()
					.right_0()
					.bottom_0()
					.safe_area_padding_at(Sides::BOTTOM | Sides::LEFT | Sides::RIGHT)
					.px(px(20.))
					.pb(px(16.))
					.type_style(theme.typography.body_medium)
					.text_color(white().opacity(0.85))
					.child(self.article.caption),
			)
	}
}
