//! Locale and RTL mirroring fixture exercising locale negotiation, CJK glyph localization,
//! automatic right-to-left mirroring of layout, scrolling, drag, grids, and anchored overlays, and
//! explicit `auto_mirrored()` opt-in for SVGs, canvases, and images.

use std::borrow::Cow;

use gpui::android::{
	AnchorAlign, AnchorSide, Bound, ContextExt, Drag, DrivenElement, DrivenValue, LayoutDirection,
	SafeAreaElement, StyledExt, TextDrawing, TextInputState, WindowExt, overlay, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, AssetSource, Axis, Bounds, Canvas, Div, Entity, Img, MouseButton,
	MouseDownEvent, ObjectFit, Pixels, Result, ScrollHandle, SharedString, SharedUri, Stateful,
	Subscription, Svg, TextStyle, Window, WindowHandle, WindowOptions, black, canvas, div, fill,
	img, point, px, relative, rgb, size, svg, white,
};

const HALF: &str = "half.svg";

const HALVES: &str = "file:///android_asset/halves.png";

/// The example's assets: its icon.
#[derive(Debug)]
pub struct Icons;

impl AssetSource for Icons {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		Ok((path == HALF).then_some(Cow::Borrowed(include_bytes!("../assets/half.svg"))))
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		Ok(HALF
			.starts_with(path)
			.then(|| HALF.into())
			.into_iter()
			.collect())
	}
}

#[gpui::android::main]
fn main() {
	Application::new().with_assets(Icons).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const GRAY: u32 = 0xdd_dddd;
const RED: u32 = 0xc0_3030;
const BLUE: u32 = 0x3b_6ea5;

const ITEMS: usize = 20;
const FEWER: usize = 6;

const JUMP: Pixels = px(250.);

/// The app's one screen.
pub struct Screen {
	greeting: &'static str,
	changes: u32,
	items: usize,
	strip: ScrollHandle,
	pressed: SharedString,
	level: Entity<DrivenValue>,
	year: Entity<TextInputState>,
	menus: bool,
	_locales: Subscription,
	_level: Subscription,
}

fn greeting(locales: &[SharedString]) -> &'static str {
	locales
		.iter()
		.find_map(|tag| match tag.split('-').next()? {
			"ar" => Some("مرحبًا"),
			"en" => Some("Hello"),
			"fr" => Some("Bonjour"),
			"he" => Some("שלום"),
			_ => None,
		})
		.unwrap_or("Hello")
}

impl Screen {
	fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let locales = cx.observe_locales(window, |screen, window, _| {
			screen.greeting = greeting(window.locales());
			screen.changes += 1;
		});
		let level = cx.new(|cx| DrivenValue::free(0., cx));
		Self {
			greeting: greeting(window.locales()),
			changes: 0,
			items: ITEMS,
			strip: ScrollHandle::new(),
			pressed: "Pressed nothing".into(),
			_level: cx.observe(&level, |_, _, cx| cx.notify()),
			level,
			year: cx.new(|cx| {
				let mut year = TextInputState::new(cx);
				year.set_text("2026", cx);
				year
			}),
			menus: false,
			_locales: locales,
		}
	}

	fn item(index: usize, cx: &Context<Self>) -> Div {
		let press = cx.listener(move |screen: &mut Self, event: &MouseDownEvent, _, cx| {
			screen.pressed = format!(
				"Pressed item {index} at {:.0}, scrolled {:.0}",
				f32::from(event.position.x),
				-f32::from(screen.strip.offset().x),
			)
			.into();
			cx.notify();
		});
		div()
			.flex_none()
			.w(px(100.))
			.p(px(12.))
			.bg(rgb(GRAY))
			.on_mouse_down(MouseButton::Left, press)
			.child(format!("Item {index}"))
	}

	fn slider(&self) -> Div {
		div()
			.h(px(32.))
			.overflow_hidden()
			.bg(rgb(GRAY))
			.drag(
				Drag::position(Axis::Horizontal, &self.level)
					.snap_points((0..=10_u8).map(|tenth| f32::from(tenth) / 10.)),
			)
			.child(
				div()
					.size_full()
					.bg(rgb(RED))
					.text_color(rgb(RED))
					.child("Level")
					.bind(
						&self.level,
						Bound::translate_x([(0., relative(-1.)), (1., relative(0.))]),
					),
			)
	}
}

impl Render for Screen {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let direction = match window.layout_direction() {
			LayoutDirection::LeftToRight => "left to right",
			LayoutDirection::RightToLeft => "right to left",
		};
		let scroll_to = |offset: Pixels| {
			cx.listener(move |screen: &mut Self, _, _, cx| {
				screen.strip.set_offset(point(-offset, px(0.)));
				cx.notify();
			})
		};
		let (others, more) = if self.items == ITEMS {
			(FEWER, "Fewer")
		} else {
			(ITEMS, "More")
		};
		let change_items = cx.listener(move |screen: &mut Self, _, _, cx| {
			screen.items = others;
			cx.notify();
		});
		let open_menus = cx.listener(|screen: &mut Self, _, _, cx| {
			screen.menus = !screen.menus;
			cx.notify();
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(12.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child(self.greeting)
			.child(format!(
				"{}, {direction}, changed {}",
				window.locales().join(" "),
				self.changes
			))
			.child("骨")
			.child(boxes())
			.child(drawings())
			.child(
				div()
					.id("strip")
					.flex()
					.gap_x(px(4.))
					.overflow_x_scroll()
					.track_scroll(&self.strip)
					.children((0..self.items).map(|index| Self::item(index, cx))),
			)
			.child(
				div()
					.id("column")
					.flex_none()
					.h(px(24.))
					.overflow_y_scroll()
					.child(part("Narrow").w(px(80.)).h(px(48.))),
			)
			.child(self.pressed.clone())
			.child(format!("Level {:.1}", self.level.read(cx).number()))
			.child(self.slider())
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(button("Jump").on_click(scroll_to(JUMP)))
					.child(button("Back").on_click(scroll_to(px(0.))))
					.child(button(more).on_click(change_items))
					.child(
						button("Menus")
							.on_click(open_menus)
							.when(self.menus, |button| {
								button
									.child(menu("Below", AnchorSide::Bottom, AnchorAlign::Start))
									.child(menu("Beside", AnchorSide::Right, AnchorAlign::Center))
							}),
					),
			)
			.child(
				div()
					.grid()
					.grid_cols(3)
					.gap_x(px(4.))
					.child(part("Wide cell").col_span(2))
					.child(part("Cell")),
			)
			.child(text_input(&self.year).p(px(8.)).bg(rgb(GRAY)))
	}
}

fn boxes() -> Div {
	div()
		.relative()
		.flex()
		.h(px(64.))
		.pt(px(8.))
		.pl(px(24.))
		.pr(px(8.))
		.border_l(px(8.))
		.border_color(rgb(RED))
		.rounded_tl(px(24.))
		.bg(rgb(GRAY))
		.child(part("First").w(px(64.)))
		.child(part("Second").ml(px(12.)))
		.child(part("Moved").ml(px(4.)).translate_x(px(20.)))
		.child(part("Badge").absolute().bottom_0().left(px(2.)))
}

fn drawings() -> Div {
	div()
		.flex()
		.gap_x(px(2.))
		.child("Drawn")
		.child(half_svg().auto_mirrored())
		.child(half_svg())
		.child(half_canvas().auto_mirrored())
		.child(half_canvas())
		.child(halves().auto_mirrored())
		.child(halves())
		.child(letter().auto_mirrored())
}

fn half_svg() -> Svg {
	svg().path(HALF).w(px(40.)).h(px(20.)).text_color(rgb(RED))
}

fn half_canvas() -> Canvas<()> {
	canvas(
		|_, _, _| (),
		|bounds, (), window, _| {
			let half = size(bounds.size.width / 2., bounds.size.height);
			window.paint_quad(fill(Bounds::new(bounds.origin, half), rgb(RED)));
		},
	)
	.w(px(40.))
	.h(px(20.))
}

fn letter() -> Canvas<()> {
	canvas(
		|_, _, _| (),
		|bounds, (), window, _| {
			let style = TextStyle {
				color: rgb(RED).into(),
				font_size: px(16.).into(),
				..TextStyle::default()
			};
			window.paint_text(bounds, "L", &style);
		},
	)
	.w(px(40.))
	.h(px(20.))
}

fn halves() -> Img {
	img(SharedUri::from(HALVES))
		.object_fit(ObjectFit::None)
		.w(px(40.))
		.h(px(20.))
}

fn part(label: &'static str) -> Div {
	div()
		.h(px(24.))
		.bg(rgb(BLUE))
		.text_color(white())
		.child(label)
}

fn button(label: &'static str) -> Stateful<Div> {
	div().id(label).p(px(12.)).bg(rgb(GRAY)).child(label)
}

fn menu(label: &'static str, side: AnchorSide, align: AnchorAlign) -> impl IntoElement {
	overlay().anchor(side, align).child(part(label).w(px(96.)))
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx| Screen::new(window, cx))
	})
}
