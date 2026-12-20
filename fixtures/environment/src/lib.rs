//! Exercises host environment readouts (viewport size, density, font scale, appearance and change
//! count, safe-area and keyboard insets, accessibility recommended timeouts, touch exploration,
//! the safe area with the system bars shown, the display's rounded corners, the insets of the
//! system bars and gestures, contrast, font weight adjustment, and the clock's format) and window
//! controls (fullscreen bars, keep-screen-on, and orientation lock).

use std::time::Duration;

use gpui::android::{
	AppExt, KeyboardAvoidingElement, SafeAreaElement, ScreenOrientation, TextInputState,
	TimedContent, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Edges, Entity, Pixels, Result, Subscription, Window,
	WindowAppearance, WindowHandle, WindowOptions, black, div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

// Matches Compose's short snackbar timeout.
const TIMEOUT: Duration = Duration::from_secs(4);
const TEXT: TimedContent = TimedContent {
	icons: false,
	text: true,
	controls: false,
};
// Compose's snackbar with an action marks icons as well as text and controls.
const TEXT_AND_CONTROLS: TimedContent = TimedContent {
	icons: true,
	text: true,
	controls: true,
};

/// The app's one screen.
pub struct Status {
	appearance_changes: u32,
	input: Entity<TextInputState>,
	screen_kept_on: bool,
	landscape: bool,
	_appearance: Subscription,
}

impl Status {
	fn controls(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		div()
			.flex()
			.gap_x(px(8.))
			.child(button(
				cx,
				"bars",
				if window.is_fullscreen() {
					"Show bars"
				} else {
					"Hide bars"
				},
				|_, window, _| window.toggle_fullscreen(),
			))
			.child(button(
				cx,
				"screen",
				if self.screen_kept_on {
					"Let sleep"
				} else {
					"Keep on"
				},
				|status, _, cx| {
					status.screen_kept_on = !status.screen_kept_on;
					cx.set_keep_screen_on(status.screen_kept_on);
				},
			))
			.child(button(
				cx,
				"orientation",
				if self.landscape {
					"Unlock"
				} else {
					"Landscape"
				},
				|status, _, cx| {
					status.landscape = !status.landscape;
					cx.set_screen_orientation(
						status.landscape.then_some(ScreenOrientation::Landscape),
					);
				},
			))
	}
}

impl Render for Status {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let viewport = window.viewport_size();
		let corners = window.display_corner_radii();
		let insets = window.window_insets();
		let appearance = window.appearance();
		let (background, color) = match appearance {
			WindowAppearance::Dark | WindowAppearance::VibrantDark => (rgb(0x1e_1f22), white()),
			WindowAppearance::Light | WindowAppearance::VibrantLight => (white().into(), black()),
		};
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.avoid_keyboard()
			.p(px(16.))
			.bg(background)
			.text_color(color)
			.child(format!(
				"Viewport: {:.2} by {:.2}",
				f32::from(viewport.width),
				f32::from(viewport.height)
			))
			.child(format!("Scale: {:.2}", window.scale_factor()))
			.child(format!("Font scale: {:.2}", window.font_scale()))
			.child(format!(
				"Appearance: {appearance:?}, changed {} times",
				self.appearance_changes
			))
			.child(format!("Safe area: {}", edges(window.safe_area_insets())))
			.child(format!(
				"Keyboard: {:.2}",
				f32::from(window.keyboard_inset())
			))
			.child(format!(
				"Timeouts: {:.2} s to read, {:.2} s to act",
				window.recommended_timeout(TIMEOUT, TEXT).as_secs_f32(),
				window
					.recommended_timeout(TIMEOUT, TEXT_AND_CONTROLS)
					.as_secs_f32()
			))
			.child(format!(
				"Touch exploration: {}",
				if window.is_touch_exploration_enabled() {
					"on"
				} else {
					"off"
				}
			))
			.child(format!(
				"Stable safe area: {}",
				edges(window.stable_safe_area_insets())
			))
			.child(format!(
				"Display corners: {:.2} {:.2} {:.2} {:.2}",
				f32::from(corners.top_left),
				f32::from(corners.top_right),
				f32::from(corners.bottom_right),
				f32::from(corners.bottom_left)
			))
			.child(format!("Status bars: {}", edges(insets.status_bars)))
			.child(format!(
				"Navigation bars: {}",
				edges(insets.navigation_bars)
			))
			.child(format!(
				"System gestures: {}",
				edges(insets.system_gestures)
			))
			.child(format!("Contrast: {:.2}", window.contrast()))
			.child(format!(
				"Font weight adjustment: {}",
				window.font_weight_adjustment()
			))
			.child(format!(
				"Clock: {} hours",
				if window.is_24_hour_format() { 24 } else { 12 }
			))
			.child(
				text_input(&self.input)
					.hint("Type here")
					.p(px(8.))
					.bg(rgb(0x88_8888)),
			)
			.child(self.controls(window, cx))
	}
}

fn edges(edges: Edges<Pixels>) -> String {
	format!(
		"{:.2} {:.2} {:.2} {:.2}",
		f32::from(edges.top),
		f32::from(edges.right),
		f32::from(edges.bottom),
		f32::from(edges.left)
	)
}

fn button(
	cx: &mut Context<Status>, id: &'static str, label: &'static str,
	click: fn(&mut Status, &mut Window, &App),
) -> impl IntoElement + use<> {
	div()
		.id(id)
		.p(px(8.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(
			cx.listener(move |status: &mut Status, _: &ClickEvent, window, cx| {
				click(status, window, cx);
				cx.notify();
			}),
		)
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Status>> {
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx: &mut Context<Status>| {
			let appearance = cx.observe_window_appearance(window, |status, _, cx| {
				status.appearance_changes += 1;
				cx.notify();
			});
			Status {
				appearance_changes: 0,
				input: cx.new(TextInputState::new),
				screen_kept_on: false,
				landscape: false,
				_appearance: appearance,
			}
		})
	})
}
