use std::time::Duration;

use crate::android::{
	HostCalendar, HostStrings, LayoutDirection, SystemBarIcons, SystemBarsStyle, SystemPalette,
	WindowInsets,
};
use crate::element::seal::Sealed;
use crate::elements::TextPresses;
use crate::node_props::NodeProps;
use crate::text_layout::LaidText;
use crate::{Corners, Edges, Pixels, SharedString, StyledText, TextLayout, TextStyle, Window};

/// What this engine adds to [`Window`]: the Activity that shows it, the icons of the system bars,
/// what covers the host's view, how large and heavy the system draws text, how long animations
/// take, how long UI that hides itself stays, whether touch exploration is on, what accessibility
/// services announce, how wide the platform prefers dialogs, the system's color palette and
/// contrast, which way the window is laid out, and the user's locales and clock.
///
/// The host measures what covers its view against the view itself. The host's `GpuiActivity`
/// draws its view edge to edge, under the system bars, the display cutout and the keyboard.
pub trait WindowExt: Sealed {
	/// Finishes the Activity that shows the window at the end of the turn, as Android's back
	/// does when the app takes none. If that Activity is gone before its host is sent the batch
	/// that finishes it, no Activity is finished.
	///
	/// The app goes on, and a new Activity, such as one the launcher starts, shows the window as
	/// it is then.
	fn finish_activity(&mut self);

	/// Hides the on-screen keyboard at the end of the turn, and leaves input focus where it is, as
	/// the keyboard's own button does. A text input that the user taps or that the app focuses
	/// afterwards shows it again.
	fn hide_keyboard(&mut self);

	/// Has accessibility services tell the user `text` at the end of the turn, as a screen reader
	/// speaks it at once, without moving its focus, as Android's `announceForAccessibility` does.
	/// Services that are off tell nothing, and nor does a host that the window is shown to from
	/// nothing at the end of the turn.
	///
	/// Android deprecates announcements for what a [live region](crate::android::Accessibility::live_region)
	/// or a [pane title](crate::android::Accessibility::pane_title) can tell: this is for what neither
	/// can, such as the end of an action that changes nothing on screen.
	fn announce_for_accessibility(&mut self, text: impl Into<SharedString>);

	/// Gives the status bar `icons` at the end of the turn, and for the rest of the window's
	/// life. Until the app gives it some, and once it gives it [`SystemBarIcons::Auto`], the status
	/// bar has the icons that show on a surface of the window's [`appearance`](Window::appearance):
	/// dark icons while it is light and light icons while it is dark, which change as it does.
	///
	/// The app draws under the bar, so only the app knows what the icons are shown on. An app
	/// whose surface there does not follow the appearance, such as one that keeps a dark theme in
	/// the system's light mode, gives the bar its icons. A new Activity that shows the window is
	/// given them again with the first batch it applies, and shows its theme's icons until then.
	fn set_status_bar_icons(&mut self, icons: SystemBarIcons);

	/// Gives the navigation bar `icons`, as
	/// [`set_status_bar_icons`](Self::set_status_bar_icons) gives the status bar its icons. Until
	/// the app gives it some, the navigation bar has the icons that show on a surface of the
	/// window's appearance, as the status bar has.
	fn set_navigation_bar_icons(&mut self, icons: SystemBarIcons);

	/// Gives both system bars the icons of `style`, as
	/// [`set_status_bar_icons`](Self::set_status_bar_icons) and
	/// [`set_navigation_bar_icons`](Self::set_navigation_bar_icons) do.
	fn set_system_bars_style(&mut self, style: SystemBarsStyle);

	/// Whether an Activity shows the window and is resumed, from Android's `onResume` to its
	/// `onPause`, as the host last said. A window that no Activity shows is not.
	///
	/// A view that asks this while it renders is not rendered again when it changes: one that
	/// shows it observes it with
	/// [`ContextExt::observe_activity_resumption`](super::ContextExt::observe_activity_resumption).
	#[must_use]
	fn is_activity_resumed(&self) -> bool;

	/// Whether an Activity shows the window and is started, from Android's `onStart` to its `onStop`,
	/// as the host last said: while the user can see it, also where another Activity in front of it or
	/// beside it has paused it. A window that no Activity shows is not.
	///
	/// A view that asks this while it renders is not rendered again when it changes: one that
	/// shows it observes it with
	/// [`ContextExt::observe_activity_start`](super::ContextExt::observe_activity_start).
	#[must_use]
	fn is_activity_started(&self) -> bool;

	/// How far the system bars and the display cutout cover the host's view at each edge. A
	/// container that has [`safe_area_padding`](super::SafeAreaElement::safe_area_padding) is
	/// padded by them without waiting for a render.
	///
	/// Every view is rendered again when they change.
	fn safe_area_insets(&self) -> Edges<Pixels>;

	/// How far the system bars and the display cutout cover the host's view at each edge while the
	/// bars are shown, which stays what [`safe_area_insets`](Self::safe_area_insets) is with the
	/// bars shown while they are hidden. A full-screen video player that hides the bars keeps its
	/// controls inside it, so they do not move as the bars come and go, nor sit under them as they
	/// show.
	///
	/// Every view is rendered again when it changes.
	fn stable_safe_area_insets(&self) -> Edges<Pixels>;

	/// How far each kind of system UI covers the host's view at each edge: the status bars, the
	/// navigation bars, the display cutout, where system gestures take swipes, the keyboard and the
	/// [stable safe area](Self::stable_safe_area_insets), each apart from the others where
	/// [`safe_area_insets`](Self::safe_area_insets) has the bars and the cutout together.
	///
	/// Every view is rendered again when they change.
	#[must_use]
	fn window_insets(&self) -> WindowInsets;

	/// The radius of the display's rounded corner at each corner of the host's window, which is 0
	/// where the window does not reach a rounded corner of the display, and before Android 12.
	///
	/// Every view is rendered again when it changes.
	fn display_corner_radii(&self) -> Corners<Pixels>;

	/// How far up from the bottom of the host's view the keyboard covers it, which is 0 while the
	/// keyboard is hidden.
	///
	/// Every view is rendered again when it changes.
	fn keyboard_inset(&self) -> Pixels;

	/// How many times its size the host draws text, as the user set in the system's settings.
	/// Text sizes follow it, and sizes in pixels and rems do not.
	///
	/// Every view is rendered again when it changes.
	fn font_scale(&self) -> f32;

	/// How much the user has Android add to the weight of text, as Android's
	/// `Configuration.fontWeightAdjustment` has it from Android 12 on: 300 while bold text is on,
	/// and 0 while it is off and before Android 12.
	///
	/// Every view is rendered again when it changes.
	#[must_use]
	fn font_weight_adjustment(&self) -> i32;

	/// How many times as long as its own an animation takes, as Android's animator duration scale
	/// has it, or 0 while animations are off.
	/// [`with_animation`](crate::AnimationExt::with_animation) follows it, and so does all that the
	/// host animates. An app that times its own frames with
	/// [`request_animation_frame`](Window::request_animation_frame) reads it itself.
	///
	/// Every view is rendered again when it changes.
	fn animator_duration_scale(&self) -> f32;

	/// How long UI that hides itself after `timeout` and shows what `content` says stays instead,
	/// as Android's `AccessibilityManager.getRecommendedTimeoutMillis` has it: the longest of
	/// `timeout` and the user's timeouts for UI that shows that. Each is the one the user set in
	/// Android's accessibility settings or, where they set none, the longest that an accessibility
	/// service asked for.
	///
	/// From Android 13 on the host reads those timeouts again each time they change. Before that
	/// Android tells of no change of them, and the host reads them again each time the window
	/// gains focus, as when the user comes back from the system's settings. Every view is rendered
	/// again when they change.
	#[must_use]
	fn recommended_timeout(&self, timeout: Duration, content: TimedContent) -> Duration;

	/// Whether a touch exploration service, such as a screen reader, is on, as Android's
	/// `AccessibilityManager.isTouchExplorationEnabled` says. While it is, the user finds what is
	/// on the screen by touching it, and reaches only what is shown, so UI that would hide its
	/// controls, or move them out of the window as the content scrolls, keeps them in sight.
	///
	/// The host reads it again each time Android tells it turned on or off. Every view is rendered
	/// again when it changes.
	#[must_use]
	fn is_touch_exploration_enabled(&self) -> bool;

	/// The width that Android first measures a dialog window that wraps its content at, the
	/// platform's `config_prefDialogWidth` for the screen: 320 dp on a phone, and on a device that
	/// has no resource by that name, which is not a public one. Material's dialogs are no wider
	/// than it, as Compose's are in such a window.
	///
	/// The host reads it again with the rest of the environment, as its view or the screen
	/// changes, and every view is rendered again when it changes.
	#[must_use]
	fn preferred_dialog_width(&self) -> Pixels;

	/// The system's color palette, which Android has from Android 12 on. The host reads it again
	/// as an Activity shows the window and on each change of the configuration, as when the
	/// wallpaper or the user's colors change.
	///
	/// Every view is rendered again when it changes.
	#[must_use]
	fn system_palette(&self) -> Option<&SystemPalette>;

	/// The contrast that the user set in Android's settings, from -1 to 1, where 0 is the standard
	/// contrast and 1 the highest, as Android's `UiModeManager.getContrast` has it from Android 14
	/// on, and 0 before. Material's medium and high contrast color schemes are for 0.5 and 1.
	///
	/// The host reads it again each time Android tells it changed. Every view is rendered again
	/// when it changes.
	#[must_use]
	fn contrast(&self) -> f32;

	/// Which way the host lays the window out, as Android resolves the layout direction of the
	/// host's view: from right to left where the language of the first of the
	/// [`locales`](Self::locales) is written so and the app's manifest has
	/// `android:supportsRtl="true"`. The host mirrors the window by itself, as [`LayoutDirection`]
	/// says, so an app asks only for what it draws differently.
	///
	/// Every view is rendered again when it changes.
	#[must_use]
	fn layout_direction(&self) -> LayoutDirection;

	/// The user's locales, the one they prefer first, each as a BCP 47 language tag such as `ar-EG`:
	/// those of the system's settings, or those that the user or the app chose for the app. There is
	/// at least one once a host has shown the window.
	///
	/// Every view is rendered again when they change. An app that keeps something in the user's
	/// language, such as a table of translations, loads it again in
	/// [`ContextExt::observe_locales`](super::ContextExt::observe_locales).
	#[must_use]
	fn locales(&self) -> &[SharedString];

	/// The host's own words for UI that comes and goes, in the user's language. An app can replace
	/// each by a string resource of the same name, which `android/host/src/main/res/values` has.
	///
	/// Every view is rendered again when they change, as they do with the [`locales`](Self::locales).
	#[must_use]
	fn host_strings(&self) -> &HostStrings;

	/// Whether the user tells the time on the 24-hour clock, as Android's
	/// `DateFormat.is24HourFormat` says: what they set in the system's settings, or what the first
	/// of their [`locales`](Self::locales) has where they set nothing.
	///
	/// The host reads it again as the time or its settings change. Every view is rendered again
	/// when it changes.
	#[must_use]
	fn is_24_hour_format(&self) -> bool;

	/// Today where the user is, and how their locale names the months and the days of the week
	/// and writes dates.
	///
	/// Every view is rendered again when it changes: with the [`locales`](Self::locales), and when
	/// the date, the time or the time zone changes.
	#[must_use]
	fn host_calendar(&self) -> &HostCalendar;

	/// Lays `text` out in `style` without showing it, in lines that are no wider than `max_width`, or
	/// in as much room as it takes, and returns the layout, whose positions are measured from the
	/// text's own corner. It is laid out as the host lays out a text on screen, on the app's thread,
	/// which it takes as much time of: measure few and short texts in a render, and a long one in
	/// answer to an event.
	///
	/// `style` is the whole style of the text, which inherits nothing here. An
	/// [`InlineImage`](crate::android::InlineImage) that has no width of its own has none in the
	/// layout, as its image is not loaded.
	///
	/// ```
	/// use gpui::android::WindowExt;
	/// use gpui::prelude::*;
	/// use gpui::{SharedString, TextStyle, Window, div, px};
	///
	/// /// A title that is as large as fits on one line of 200 px.
	/// struct Title(SharedString);
	///
	/// impl Render for Title {
	/// 	fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
	/// 		let fits = |size: f32| {
	/// 			let style = TextStyle {
	/// 				font_size: px(size).into(),
	/// 				..TextStyle::default()
	/// 			};
	/// 			let layout = window.measure_text(self.0.clone(), &style, None);
	/// 			layout.metrics().size.width <= px(200.)
	/// 		};
	/// 		let size = [32., 28., 24., 20.].into_iter().find(|&size| fits(size));
	/// 		div()
	/// 			.w(px(200.))
	/// 			.truncate()
	/// 			.text_size(px(size.unwrap_or(16.)))
	/// 			.child(self.0.clone())
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn measure_text(
		&self, text: impl Into<StyledText>, style: &TextStyle, max_width: Option<Pixels>,
	) -> TextLayout;
}

/// What UI that hides itself after a while shows, which picks the user's timeouts that it stays
/// for, as the flags of Android's `getRecommendedTimeoutMillis` and the arguments of Compose's
/// `calculateRecommendedTimeoutMillis` do. See [`WindowExt::recommended_timeout`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TimedContent {
	/// Whether it shows icons, as `FLAG_CONTENT_ICONS` says. With them it stays for the timeout of
	/// UI without controls.
	pub icons: bool,
	/// Whether it shows text, as `FLAG_CONTENT_TEXT` says. With it it stays for the timeout of UI
	/// without controls.
	pub text: bool,
	/// Whether it shows controls, as `FLAG_CONTENT_CONTROLS` says. With them it stays for the
	/// timeout of UI with controls.
	pub controls: bool,
}

impl Sealed for Window {}

impl WindowExt for Window {
	fn measure_text(
		&self, text: impl Into<StyledText>, style: &TextStyle, max_width: Option<Pixels>,
	) -> TextLayout {
		let locate = |source: &_| self.locate_image(source);
		let presses = TextPresses::default();
		let props = NodeProps::for_text(text.into(), &presses, style, &locate, self.rem_size());
		let laid_out_by = props.laid_out_text();
		let layout = TextLayout::new(laid_out_by.text.clone());
		layout.shows(LaidText::measured(
			laid_out_by,
			max_width,
			self.text_layouts(),
			self.environment(),
		));
		layout
	}

	fn finish_activity(&mut self) {
		self.activity_commands.finish = true;
	}

	fn hide_keyboard(&mut self) {
		self.activity_commands.hide_keyboard = true;
	}

	fn announce_for_accessibility(&mut self, text: impl Into<SharedString>) {
		self.activity_commands.announcements.push(text.into());
	}

	fn set_status_bar_icons(&mut self, icons: SystemBarIcons) {
		self.system_bars.set_status(icons);
	}

	fn set_navigation_bar_icons(&mut self, icons: SystemBarIcons) {
		self.system_bars.set_navigation(icons);
	}

	fn set_system_bars_style(&mut self, style: SystemBarsStyle) {
		self.system_bars.set_style(style);
	}

	fn is_activity_resumed(&self) -> bool {
		self.activity.is_resumed()
	}

	fn is_activity_started(&self) -> bool {
		self.activity.is_started()
	}

	fn safe_area_insets(&self) -> Edges<Pixels> {
		self.environment().safe_area
	}

	fn stable_safe_area_insets(&self) -> Edges<Pixels> {
		self.environment().window_insets.stable
	}

	fn window_insets(&self) -> WindowInsets {
		self.environment().window_insets
	}

	fn display_corner_radii(&self) -> Corners<Pixels> {
		self.environment().display_corner_radii
	}

	fn keyboard_inset(&self) -> Pixels {
		self.environment().window_insets.ime.bottom
	}

	fn font_scale(&self) -> f32 {
		self.environment().font_scale
	}

	fn font_weight_adjustment(&self) -> i32 {
		self.environment().font_weight_adjustment
	}

	fn animator_duration_scale(&self) -> f32 {
		self.environment().animator_duration_scale
	}

	fn recommended_timeout(&self, timeout: Duration, content: TimedContent) -> Duration {
		let environment = self.environment();
		let mut recommended = timeout;
		if content.icons || content.text {
			recommended = recommended.max(environment.non_interactive_ui_timeout);
		}
		if content.controls {
			recommended = recommended.max(environment.interactive_ui_timeout);
		}
		recommended
	}

	fn is_touch_exploration_enabled(&self) -> bool {
		self.environment().touch_exploration_enabled
	}

	fn preferred_dialog_width(&self) -> Pixels {
		self.environment().preferred_dialog_width
	}

	fn system_palette(&self) -> Option<&SystemPalette> {
		self.environment().system_palette.as_deref()
	}

	fn contrast(&self) -> f32 {
		self.environment().contrast
	}

	fn layout_direction(&self) -> LayoutDirection {
		self.environment().layout_direction
	}

	fn locales(&self) -> &[SharedString] {
		&self.environment().locales
	}

	fn host_strings(&self) -> &HostStrings {
		&self.environment().host_strings
	}

	fn is_24_hour_format(&self) -> bool {
		self.environment().is_24_hour_format
	}

	fn host_calendar(&self) -> &HostCalendar {
		&self.environment().host_calendar
	}
}
