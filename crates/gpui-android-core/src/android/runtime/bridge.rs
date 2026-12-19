use std::cell::RefCell;
use std::time::Duration;

use gpui_android_layout::{Constraint, Insets, LayoutTree, Size};
use gpui_android_wire::{
	AccessibilityAction, AttachmentId, Batch, BatchSeq, ClickSource, DefiniteLength, ImageLoad,
	Length, NodeId, PointerPhase, Prop, PropId, ValueId, WIRE_VERSION,
};
use jni::errors::{Result, ThrowRuntimeExAndDefault};
use jni::objects::{
	JByteArray, JClass, JFloatArray, JIntArray, JLongArray, JObject, JObjectArray, JString,
};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, JValue, JValueOwned, jni_mangle, jni_sig, jni_str};

use crate::android::android_key::AndroidKey;
use crate::android::runtime::app_thread::{self, AppThread};
use crate::android::{
	AppCallId, DragEnded, Environment, HostCalendar, HostError, HostEvent, HostStrings, KeyClaims,
	KeyId, LayoutDirection, RangeAction, RequestId, Settled, SystemPalette,
};
use crate::{
	Corners, Edges, KeyDownEvent, KeyUpEvent, SharedString, WindowAppearance, image_location, px,
	svg_renderer,
};

thread_local! {
	// Android calls every native here that uses this on the main thread.
	static MAIN_THREAD: RefCell<MainThread> = const {
		RefCell::new(MainThread {
			app: None,
			attachments: 0,
			attached: Vec::new(),
			keys: 0,
		})
	};
}

struct MainThread {
	/// The app thread, once [`start`](Self::start) has started it.
	app: Option<AppThread>,
	/// How many attachments there have been. The last one's id is this number.
	attachments: u32,
	/// The hosts that are attached now, each for a window of its own.
	attached: Vec<Attached>,
	/// How many keys the app has been offered. The last one's id is this number.
	keys: u32,
}

impl MainThread {
	fn attached(&mut self, attachment: jint) -> &mut Attached {
		let id = AttachmentId(attachment.cast_unsigned());
		self.attached
			.iter_mut()
			.find(|attached| attached.id == id)
			.expect("the host calls this only while it is attached")
	}

	/// Starts the app thread, unless it runs. `class` is the Kotlin `Bridge`.
	fn start(&mut self, env: &mut Env<'_>, class: &JClass<'_>) -> Result<()> {
		if self.app.is_none() {
			let bridge = env.new_global_ref(class)?;
			self.app = Some(app_thread::start(env.get_java_vm()?, bridge));
		}
		Ok(())
	}

	fn app(&self) -> &AppThread {
		self.app
			.as_ref()
			.expect("the host tells the app nothing before it attaches or calls a method")
	}

	fn send(&self, event: HostEvent) {
		self.app()
			.events
			.send(event)
			.expect("the app thread runs for the life of the process");
	}
}

/// A host that is attached now.
struct Attached {
	id: AttachmentId,
	tree: LayoutTree,
	/// Four numbers a node, indexed by node id: what the last layout of the node gave it.
	frames: Vec<f32>,
	/// The props that follow frames whose values changed since the host last took them, as
	/// [`native_frame_lengths`] gives them.
	followed: Vec<u8>,
	/// The driven values whose ranges follow frames and changed since the host last took them, as
	/// [`native_value_ranges`] gives them.
	ranged: Vec<u8>,
}

#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_wire_version<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) -> jint {
	WIRE_VERSION.cast_signed()
}

/// What a host tells of its view and the screen the view is on, in pixels.
struct Screen {
	width: jfloat,
	height: jfloat,
	density: jfloat,
	font_scale: jfloat,
	/// How many times as long as its own an animation takes, or 0 while animations are off.
	duration_scale: jfloat,
	/// How many milliseconds UI with controls that hides itself stays at least, as the user or an
	/// accessibility service asked, or 0 where none asked.
	interactive_timeout: jint,
	/// How many milliseconds UI with only text or icons that hides itself stays at least, or 0.
	non_interactive_timeout: jint,
	/// Whether a touch exploration service, such as a screen reader, is on.
	touch_exploration: bool,
	/// How far the system bars and the display cutout cover the view at each edge.
	safe_area: Insets,
	/// How far the system bars and the display cutout cover the view at each edge while the bars
	/// are shown, whether or not they are.
	stable_safe_area: Edges<jfloat>,
	/// The radius of the display's rounded corner at each corner of the window, or 0 where it
	/// reaches none.
	corner_radii: Corners<jfloat>,
	/// How far up from the bottom of the view the keyboard covers it.
	keyboard: jfloat,
	/// The platform's preferred dialog width, `config_prefDialogWidth`, or 0 where it has none by that
	/// name.
	dialog_width: jfloat,
	dark: bool,
	palette: Option<Box<SystemPalette>>,
	/// Whether the host lays its view out from right to left.
	rtl: bool,
	/// The language tags of the user's locales, with a comma between them.
	locales: String,
	host_strings: Box<HostStrings>,
	host_calendar: Box<HostCalendar>,
}

impl Screen {
	fn environment(self) -> Environment {
		let dp = |pixels: f32| px(pixels / self.density);
		Environment {
			viewport_size: crate::size(dp(self.width), dp(self.height)),
			scale_factor: self.density,
			font_scale: self.font_scale,
			animator_duration_scale: self.duration_scale,
			interactive_ui_timeout: millis(self.interactive_timeout),
			non_interactive_ui_timeout: millis(self.non_interactive_timeout),
			touch_exploration_enabled: self.touch_exploration,
			safe_area: Edges {
				top: dp(self.safe_area.top),
				right: dp(self.safe_area.right),
				bottom: dp(self.safe_area.bottom),
				left: dp(self.safe_area.left),
			},
			stable_safe_area: self.stable_safe_area.map(|&inset| dp(inset)),
			display_corner_radii: self.corner_radii.map(|&radius| dp(radius)),
			keyboard_inset: dp(self.keyboard),
			preferred_dialog_width: if self.dialog_width > 0. {
				dp(self.dialog_width)
			} else {
				Environment::default().preferred_dialog_width
			},
			appearance: if self.dark {
				WindowAppearance::Dark
			} else {
				WindowAppearance::Light
			},
			system_palette: self.palette,
			layout_direction: if self.rtl {
				LayoutDirection::RightToLeft
			} else {
				LayoutDirection::LeftToRight
			},
			locales: self
				.locales
				.split(',')
				.map(|tag| tag.to_owned().into())
				.collect(),
			host_strings: self.host_strings,
			host_calendar: self.host_calendar,
		}
	}
}

/// The duration of `millis` milliseconds, which the host reads as the longer of a timeout and 0.
fn millis(millis: jint) -> Duration {
	Duration::from_millis(u64::try_from(millis).expect("the host reads no timeout below 0"))
}

/// The system palette whose colors `colors` holds, as the host's `systemPalette` reads them, if
/// the host has one.
fn system_palette(env: &Env<'_>, colors: &JIntArray<'_>) -> Result<Option<Box<SystemPalette>>> {
	if colors.is_null() {
		return Ok(None);
	}
	let mut argb = vec![0; colors.len(env)?];
	colors.get_region(env, 0, &mut argb)?;
	Ok(Some(Box::new(SystemPalette::from_argb(&argb))))
}

/// The strings that `strings` holds, in the order that the host's `hostStrings` reads them in.
fn read_host_strings<'local>(
	env: &mut Env<'local>, strings: &JObjectArray<'local, JString<'local>>,
) -> Result<Box<HostStrings>> {
	let mut at = 0;
	let mut next = || -> Result<SharedString> {
		let string = strings.get_element(env, at)?.try_to_string(env)?;
		at += 1;
		Ok(string.into())
	};
	Ok(Box::new(HostStrings {
		bottom_sheet: next()?,
		drag_handle: next()?,
		dialog: next()?,
		alert: next()?,
		dismiss: next()?,
		navigation_rail: next()?,
		navigation_menu: next()?,
		tooltip: next()?,
		show_tooltip: next()?,
		range_start: next()?,
		range_end: next()?,
		side_sheet: next()?,
		menu_expanded: next()?,
		menu_collapsed: next()?,
		toggle_dropdown_menu: next()?,
		search: next()?,
		suggestions_available: next()?,
		date_picker_title: next()?,
		date_picker_headline: next()?,
		date_picker_switch_to_year_selection: next()?,
		date_picker_switch_to_day_selection: next()?,
		date_picker_switch_to_next_month: next()?,
		date_picker_switch_to_previous_month: next()?,
		date_picker_navigate_to_year_description: next()?,
		date_picker_headline_description: next()?,
		date_picker_no_selection_description: next()?,
		date_picker_today_description: next()?,
		date_picker_year_picker_pane_title: next()?,
		date_input_title: next()?,
		date_input_headline: next()?,
		date_input_label: next()?,
		date_input_headline_description: next()?,
		date_input_no_input_description: next()?,
		date_input_invalid_not_allowed: next()?,
		date_input_invalid_for_pattern: next()?,
		date_input_invalid_year_range: next()?,
		date_picker_switch_to_calendar_mode: next()?,
		date_picker_switch_to_input_mode: next()?,
		am: next()?,
		pm: next()?,
		select_am_or_pm: next()?,
		select_hour: next()?,
		select_minutes: next()?,
		hour_suffix: next()?,
		hour_24h_suffix: next()?,
		minute_suffix: next()?,
		hour: next()?,
		minute: next()?,
		hour_text_field: next()?,
		minute_text_field: next()?,
		hour_error: next()?,
		hour_error_24h: next()?,
		minute_error: next()?,
	}))
}

/// The calendar of a host whose locale's names, patterns and zero digit `strings` holds, in the
/// order that the host's `calendarNames` reads them in, whose week starts on `first_day_of_week`
/// and where today is `today` days since 1 January 1970.
fn read_host_calendar<'local>(
	env: &mut Env<'local>, strings: &JObjectArray<'local, JString<'local>>,
	first_day_of_week: jint, today: jlong,
) -> Result<Box<HostCalendar>> {
	let mut at = 0;
	let mut next = || -> Result<SharedString> {
		let string = strings.get_element(env, at)?.try_to_string(env)?;
		at += 1;
		Ok(string.into())
	};
	let months = names(&mut next)?;
	let standalone_months = names(&mut next)?;
	let short_months = names(&mut next)?;
	let weekdays = names(&mut next)?;
	let standalone_weekdays = names(&mut next)?;
	let narrow_weekdays = names(&mut next)?;
	Ok(Box::new(HostCalendar {
		today,
		first_day_of_week: u8::try_from(first_day_of_week)
			.expect("the host numbers the days of the week from 1 to 7"),
		months,
		standalone_months,
		short_months,
		weekdays,
		standalone_weekdays,
		narrow_weekdays,
		short_date_pattern: next()?,
		year_month_pattern: next()?,
		year_abbr_month_day_pattern: next()?,
		year_month_weekday_day_pattern: next()?,
		zero_digit: next()?
			.chars()
			.next()
			.expect("the host gives the zero digit as a string of it"),
	}))
}

fn names<const N: usize>(
	next: &mut impl FnMut() -> Result<SharedString>,
) -> Result<[SharedString; N]> {
	let names: Vec<SharedString> = (0..N).map(|_| next()).collect::<Result<_>>()?;
	Ok(names.try_into().expect("N strings were read"))
}

/// Attaches a host that shows the window called `window`, or the one with no name if that is null,
/// and whose view and screen are as [`native_environment`] takes them. Returns the id of the new
/// attachment, which each native that is of one host takes first.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_attach<'local>(
	mut env: EnvUnowned<'local>, class: JClass<'local>, window: JString<'local>, width: jfloat,
	height: jfloat, density: jfloat, font_scale: jfloat, duration_scale: jfloat,
	interactive_timeout: jint, non_interactive_timeout: jint, touch_exploration: jboolean,
	top: jfloat, right: jfloat, bottom: jfloat, left: jfloat, stable_top: jfloat,
	stable_right: jfloat, stable_bottom: jfloat, stable_left: jfloat, top_left_radius: jfloat,
	top_right_radius: jfloat, bottom_right_radius: jfloat, bottom_left_radius: jfloat,
	keyboard: jfloat, dialog_width: jfloat, dark: jboolean, palette: JIntArray<'local>,
	rtl: jboolean, locales: JString<'local>, host_strings: JObjectArray<'local, JString<'local>>,
	calendar: JObjectArray<'local, JString<'local>>, first_day_of_week: jint, today: jlong,
) -> jint {
	env.with_env_no_catch(|env| -> Result<jint> {
		let screen = Screen {
			width,
			height,
			density,
			font_scale,
			duration_scale,
			interactive_timeout,
			non_interactive_timeout,
			touch_exploration,
			safe_area: Insets {
				top,
				right,
				bottom,
				left,
			},
			stable_safe_area: Edges {
				top: stable_top,
				right: stable_right,
				bottom: stable_bottom,
				left: stable_left,
			},
			corner_radii: Corners {
				top_left: top_left_radius,
				top_right: top_right_radius,
				bottom_right: bottom_right_radius,
				bottom_left: bottom_left_radius,
			},
			keyboard,
			dialog_width,
			dark,
			palette: system_palette(env, &palette)?,
			rtl,
			locales: locales.try_to_string(env)?,
			host_strings: read_host_strings(env, &host_strings)?,
			host_calendar: read_host_calendar(env, &calendar, first_day_of_week, today)?,
		};
		let window = if window.is_null() {
			None
		} else {
			Some(window.try_to_string(env)?.into())
		};
		MAIN_THREAD.with_borrow_mut(|main| {
			main.start(env, &class)?;
			main.attachments = main
				.attachments
				.checked_add(1)
				.expect("fewer than 2^32 activities attach in the life of a process");
			let id = AttachmentId(main.attachments);
			let mut tree = LayoutTree::new(density);
			tree.set_safe_area(screen.safe_area);
			tree.set_keyboard(screen.keyboard);
			main.attached.push(Attached {
				id,
				tree,
				frames: Vec::new(),
				followed: Vec::new(),
				ranged: Vec::new(),
			});
			main.send(HostEvent::Attached {
				attachment: id,
				window,
				environment: screen.environment(),
			});
			Ok(id.0.cast_signed())
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_detach<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.attached.retain(|attached| attached.id != attachment);
		main.send(HostEvent::Detached { attachment });
	});
}

/// Checks `batch`, which is written for `attachment`, and takes its layout props. The
/// host then gives the same ops to its views, and the props that the batch stopped from following
/// frames, which [`native_frame_lengths`] gives it.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_apply<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
	batch: JByteArray<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let bytes = env.convert_byte_array(&batch)?;
		let batch = Batch::parse(&bytes).expect("the engine writes batches that decode");
		MAIN_THREAD.with_borrow_mut(|main| {
			let Attached {
				id, tree, followed, ..
			} = main.attached(attachment);
			assert_eq!(
				batch.header().attachment,
				*id,
				"the host applies only a batch written for its own attachment"
			);
			tree.apply(&batch)
				.expect("the engine writes batches that leave one well-formed tree");
			tree.unfollow_frame_lengths(|node, prop| write_followed(followed, node, prop));
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_applied<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		let seq = BatchSeq(seq.cast_unsigned());
		main.send(HostEvent::Applied { attachment, seq });
	});
}

/// Tells the app that `source`, the code of a [`ClickSource`], clicked the view of `node` when
/// `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_click<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	source: jint,
) {
	let source = click_source(source);
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Click {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			source,
		});
	});
}

/// Tells the app that `source`, the code of a [`ClickSource`], made a long press on the view of
/// `node` when `seq` was the last batch applied, with a finger that came down at (`x`, `y`) in the
/// host's view, in dp, if it is a touch.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_long_press<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	source: jint, x: jfloat, y: jfloat,
) {
	let source = click_source(source);
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::LongPress {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			source,
			x,
			y,
		});
	});
}

/// Tells the app that a touch tapped the view of `node` twice when `seq` was the last batch
/// applied, with a finger that came down for the second tap at (`x`, `y`) in the host's view, in dp.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_double_tap<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	x: jfloat, y: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::DoubleTap {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			x,
			y,
		});
	});
}

/// Tells the app that a touch tapped the range `range`, by its index among the text's clickable
/// ranges, of the text `node` when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_text_click<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	range: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::TextClick {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			range: range.cast_unsigned(),
		});
	});
}

/// Tells the app that a touch long pressed the range `range`, by its index among the text's
/// long-pressable ranges, of the text `node` when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_text_long_press<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	range: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::TextLongPress {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			range: range.cast_unsigned(),
		});
	});
}

/// Tells the app that the user let go of a pull of the list `node` far enough down to refresh it
/// when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_refresh<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListRefresh {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
		});
	});
}

/// Tells the app that the user let go of the row `from` of the list `node` at `to`, having dragged
/// it there, when `seq` was the last batch applied and the list was as of `version`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_reorder<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	version: jint, from: jint, to: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListReorder {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			version: version.cast_unsigned(),
			from: from.cast_unsigned(),
			to: to.cast_unsigned(),
		});
	});
}

fn click_source(code: jint) -> ClickSource {
	u8::try_from(code)
		.ok()
		.and_then(ClickSource::from_code)
		.expect("the host has the click sources of the wire version it checked when it loaded")
}

/// Tells the app that a touch went down and came up on the modal overlay `node` and on none of its
/// children when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_outside_click<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::OutsideClick {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
		});
	});
}

/// Tells the app that the host took back for `node` when `seq` was the last batch applied, at the
/// end of a predictive back gesture if `gesture`, which settled the node's back value if `settled`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_back<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	gesture: jboolean, settled: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Back {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			gesture,
			settled,
		});
	});
}

/// Tells the app that an accessibility service asked for `action`, the code of an
/// [`AccessibilityAction`], on the view of `node` when `seq` was the last batch applied. `value`
/// is the value to set, which is read only for a set.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_accessibility_action<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	action: jint, value: jfloat,
) {
	let action = u8::try_from(action)
		.ok()
		.and_then(AccessibilityAction::from_code)
		.expect(
			"the host has the accessibility actions of the wire version it checked when it loaded",
		);
	let seq = BatchSeq(seq.cast_unsigned());
	let node = NodeId(node.cast_unsigned());
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		let range = |action| HostEvent::RangeAction {
			attachment,
			seq,
			node,
			action,
		};
		main.send(match action {
			AccessibilityAction::SetValue => range(RangeAction::Set(value)),
			AccessibilityAction::Increment => range(RangeAction::Increment),
			AccessibilityAction::Decrement => range(RangeAction::Decrement),
			AccessibilityAction::Dismiss => HostEvent::DismissAction {
				attachment,
				seq,
				node,
			},
		});
	});
}

/// Tells the app that the view of `node` is laid out `width` by `height` dp, `x` dp right and
/// `y` dp down of the top left of the node it is in, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_laid_out<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	x: jfloat, y: jfloat, width: jfloat, height: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Layout {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			x,
			y,
			width,
			height,
		});
	});
}

/// Tells the app that the view of `node` is drawn `width` by `height` dp, `x` dp from the start
/// edge and `y` dp down from the top of the host's view, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_laid_out_in_window<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	x: jfloat, y: jfloat, width: jfloat, height: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::LayoutInWindow {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			x,
			y,
			width,
			height,
		});
	});
}

/// Tells the app that the pointer went through `phase`, the code of a [`PointerPhase`], at
/// (`x`, `y`) dp in the host's view when `seq` was the last batch applied. `node` is the node
/// the phase is reported on, or -1 for none.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_pointer<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	phase: jint, x: jfloat, y: jfloat,
) {
	let phase = u8::try_from(phase)
		.ok()
		.and_then(PointerPhase::from_code)
		.expect("the host has the pointer phases of the wire version it checked when it loaded");
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Pointer {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: (node != -1).then(|| NodeId(node.cast_unsigned())),
			phase,
			x,
			y,
		});
	});
}

/// Tells the app that a mouse or a stylus started to hover over the view of `node` if `hovered`, and
/// stopped if not, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_hover<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	hovered: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Hover {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			hovered,
		});
	});
}

/// Tells the app that the view of `node`, which scrolls, has its children `x` dp left and `y` dp
/// up of where they start.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_scroll<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, x: jfloat,
	y: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Scroll {
			attachment,
			node: NodeId(node.cast_unsigned()),
			x,
			y,
		});
	});
}

/// Tells the app that the view of the canvas `node` is laid out `width` by `height` dp.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_canvas_size<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, width: jfloat,
	height: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::CanvasSize {
			attachment,
			node: NodeId(node.cast_unsigned()),
			width,
			height,
		});
	});
}

/// Tells the app that the load of the image at `source` for the image `node` stands as `load`, the
/// code of an [`ImageLoad`].
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_image_load<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint,
	source: JString<'local>, load: jint,
) {
	let load = u8::try_from(load)
		.ok()
		.and_then(ImageLoad::from_code)
		.expect("the host has the image loads of the wire version it checked when it loaded");
	env.with_env_no_catch(|env| -> Result<()> {
		let source = source.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::ImageLoad {
				attachment,
				node: NodeId(node.cast_unsigned()),
				source,
				load,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that the host wants a node for each of the rows from `start` up to `end` of
/// the list `node`, which it has as it is after the splice that gave it `version`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_range<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, version: jint,
	start: jint, end: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListRange {
			attachment,
			node: NodeId(node.cast_unsigned()),
			version: version.cast_unsigned(),
			start: start.cast_unsigned(),
			end: end.cast_unsigned(),
		});
	});
}

/// Tells the app that the list `node`, which the host has as it is after the splice that gave it
/// `version`, has the rows from `first` up to `end` in sight with the top of the row `first`
/// `offset` dp above the top of the list, and whether the list is at its start.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_scroll<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, version: jint,
	first: jint, end: jint, offset: jfloat, at_start: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListScroll {
			attachment,
			node: NodeId(node.cast_unsigned()),
			version: version.cast_unsigned(),
			first: first.cast_unsigned(),
			end: end.cast_unsigned(),
			offset,
			at_start,
		});
	});
}

/// Tells the app that input focus moved to the view of `node`, or to none of the host's views if
/// it is -1, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_focus_changed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::FocusChanged {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: (node != -1).then(|| NodeId(node.cast_unsigned())),
		});
	});
}

/// Offers the app a key that went down, which the other arguments tell of as [`AndroidKey`] has them
/// and which repeats if `held`, if the app could use it or the host `waits` for what becomes of a key
/// before it. Returns the id that `Bridge.keyAnswered` calls the key, or 0 if the app is not offered it.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_key_down<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, code: jint, meta: jint,
	plain: jint, typed: jint, held: jboolean, waits: jboolean,
) -> jint {
	let key = AndroidKey {
		code,
		meta,
		plain,
		typed,
	};
	let Some(keystroke) = key.keystroke() else {
		return 0;
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		if !waits && !main.app().key_claims.lock().claim(&keystroke) {
			return 0;
		}
		main.keys = main
			.keys
			.checked_add(1)
			.expect("fewer than 2^32 keys go down in the life of a process");
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::KeyDown {
			attachment,
			key: KeyId(main.keys),
			event: KeyDownEvent {
				keystroke,
				is_held: held,
			},
		});
		main.keys.cast_signed()
	})
}

/// Tells the app, if it listens to keys, that a key came up, which the arguments tell of as
/// [`AndroidKey`] has them.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_key_up<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, code: jint, meta: jint,
	plain: jint, typed: jint,
) {
	let key = AndroidKey {
		code,
		meta,
		plain,
		typed,
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		let listens = *main.app().key_claims.lock() == KeyClaims::All;
		if listens && let Some(keystroke) = key.keystroke() {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::KeyUp {
				attachment,
				event: KeyUpEvent { keystroke },
			});
		}
	});
}

/// Tells the app that the host moved the driven value `value` to `number` when `seq` was the last
/// batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_value_changed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, value: jint,
	number: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ValueChanged {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			value: ValueId(value.cast_unsigned()),
			number,
		});
	});
}

/// Tells the app that the host stopped the animation `token` of the driven value `value` at
/// `number`, which is the animation's target if `completed`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_value_settled<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, value: jint, token: jint,
	completed: jboolean, number: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		let settled = if completed {
			Settled::Completed(number)
		} else {
			Settled::Interrupted(number)
		};
		main.send(HostEvent::ValueSettled {
			attachment,
			value: ValueId(value.cast_unsigned()),
			token: token.cast_unsigned(),
			settled,
		});
	});
}

/// Tells the app that a finger took the driven value `value` to move it with a drag or a pinch.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_drag_started<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, value: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::DragStarted {
			attachment,
			value: ValueId(value.cast_unsigned()),
		});
	});
}

/// Tells the app that a drag of the driven value `value` ended when `seq` was the last batch
/// applied: at `number`, on the snap point at `snap` if it is not -1, or cancelled there.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_drag_ended<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, value: jint,
	cancelled: jboolean, snap: jint, number: jfloat,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		let ended = if cancelled {
			DragEnded::Cancelled(number)
		} else {
			DragEnded::Settled {
				snap: usize::try_from(snap).ok(),
				number,
			}
		};
		main.send(HostEvent::DragEnded {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			value: ValueId(value.cast_unsigned()),
			ended,
		});
	});
}

/// Tells the app that the host's view is `width` by `height` pixels at `density` pixels to the dp,
/// that the host draws text `font_scale` times its size and animations `duration_scale` times as
/// long as their own, that UI that hides itself stays at least `interactive_timeout`
/// milliseconds with controls and `non_interactive_timeout` without, that a touch exploration
/// service is on if `touch_exploration`, that the system bars and the display cutout cover the
/// view `top`, `right`, `bottom` and `left` pixels in from its edges, and `stable_top`,
/// `stable_right`, `stable_bottom` and `stable_left` while the bars are shown, that the display's
/// rounded corners at the window's corners are `top_left_radius`, `top_right_radius`,
/// `bottom_right_radius` and `bottom_left_radius` pixels in radius, or 0 where there is none, that
/// the keyboard covers it `keyboard` pixels up from its bottom, that the platform prefers dialogs
/// `dialog_width` pixels wide, or 0 where it has no such width, and whether the system is in dark
/// mode. `palette` is the colors of the system's palette, as the host's `systemPalette` reads
/// them, or null where it has none. The host shows the mirror image of the layout if `rtl`, and
/// each x that crosses this bridge is then from the right, each right and left swapped with it.
/// `locales` is the language tags of the user's locales, as `LocaleList.toLanguageTags` writes
/// them, and `host_strings` the strings of [`HostStrings`] in the user's language, as the host's
/// `hostStrings` reads them. `calendar` is the names, patterns and zero digit of [`HostCalendar`],
/// as the host's `calendarNames` reads them, `first_day_of_week` the day its weeks start on and
/// `today` today's date as a number of days since 1 January 1970.
///
/// Returns whether that pads a node differently, which is when the host lays its views out again.
/// A host whose density, font scale, layout direction or locales change attaches again instead.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_environment<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, width: jfloat,
	height: jfloat, density: jfloat, font_scale: jfloat, duration_scale: jfloat,
	interactive_timeout: jint, non_interactive_timeout: jint, touch_exploration: jboolean,
	top: jfloat, right: jfloat, bottom: jfloat, left: jfloat, stable_top: jfloat,
	stable_right: jfloat, stable_bottom: jfloat, stable_left: jfloat, top_left_radius: jfloat,
	top_right_radius: jfloat, bottom_right_radius: jfloat, bottom_left_radius: jfloat,
	keyboard: jfloat, dialog_width: jfloat, dark: jboolean, palette: JIntArray<'local>,
	rtl: jboolean, locales: JString<'local>, host_strings: JObjectArray<'local, JString<'local>>,
	calendar: JObjectArray<'local, JString<'local>>, first_day_of_week: jint, today: jlong,
) -> jboolean {
	env.with_env_no_catch(|env| -> Result<jboolean> {
		let screen = Screen {
			width,
			height,
			density,
			font_scale,
			duration_scale,
			interactive_timeout,
			non_interactive_timeout,
			touch_exploration,
			safe_area: Insets {
				top,
				right,
				bottom,
				left,
			},
			stable_safe_area: Edges {
				top: stable_top,
				right: stable_right,
				bottom: stable_bottom,
				left: stable_left,
			},
			corner_radii: Corners {
				top_left: top_left_radius,
				top_right: top_right_radius,
				bottom_right: bottom_right_radius,
				bottom_left: bottom_left_radius,
			},
			keyboard,
			dialog_width,
			dark,
			palette: system_palette(env, &palette)?,
			rtl,
			locales: locales.try_to_string(env)?,
			host_strings: read_host_strings(env, &host_strings)?,
			host_calendar: read_host_calendar(env, &calendar, first_day_of_week, today)?,
		};
		Ok(MAIN_THREAD.with_borrow_mut(|main| {
			let attached = main.attached(attachment);
			let padded_anew = attached.tree.set_safe_area(screen.safe_area);
			let attachment = attached.id;
			main.send(HostEvent::Environment {
				attachment,
				environment: screen.environment(),
			});
			padded_anew
		}))
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Pads the nodes that avoid the keyboard by `keyboard`, how far up from the bottom of the host's
/// view the keyboard covers it in this frame. While the keyboard moves, that is not what the app
/// was told, which is where the keyboard ends.
///
/// Returns whether that pads a node differently, which is when the host lays its views out again.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_keyboard<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, keyboard: jfloat,
) -> jboolean {
	MAIN_THREAD.with_borrow_mut(|main| main.attached(attachment).tree.set_keyboard(keyboard))
}

/// Tells the app that the Activity that shows the host was resumed, or paused if not `resumed`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_activity_resumed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, resumed: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(if resumed {
			HostEvent::Resumed { attachment }
		} else {
			HostEvent::Paused { attachment }
		});
	});
}

/// Tells the app that the Activity that shows the host was started, or stopped if not `started`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_activity_started<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, started: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(if started {
			HostEvent::Started { attachment }
		} else {
			HostEvent::Stopped { attachment }
		});
	});
}

/// Returns how many turns the app ran since the last call, how long they took together and how long
/// the longest took, in nanoseconds.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_turn_times<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>,
) -> JLongArray<'local> {
	env.with_env_no_catch(|env| -> Result<JLongArray<'local>> {
		// Before the first attachment starts the app thread, it has run no turns.
		let times = MAIN_THREAD
			.with_borrow(|main| main.app.as_ref().map_or([0; 3], |app| app.turns.take()));
		let array = env.new_long_array(times.len())?;
		array.set_region(env, 0, &times)?;
		Ok(array)
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Tells the app that the host drew a frame at `time`, in nanoseconds, as Android's
/// `Choreographer` tells.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_frame<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, time: jlong,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		// `Choreographer` counts from boot, so its time is never negative.
		let time = Duration::from_nanos(time.cast_unsigned());
		main.send(HostEvent::Frame { attachment, time });
	});
}

/// Tells the app that the host's window gained input focus, or lost it if not `active`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_window_active<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, active: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::WindowActive { attachment, active });
	});
}

/// Lets go of `row`, a node that the host was given for a row of the list `node`, and tells the
/// app.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_row_released<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, row: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let (node, row) = (NodeId(node.cast_unsigned()), NodeId(row.cast_unsigned()));
		let attached = main.attached(attachment);
		attached.tree.release_row(node, row);
		let attachment = attached.id;
		main.send(HostEvent::RowReleased {
			attachment,
			node,
			row,
		});
	});
}

/// Measures the text input `node` again at the next layout, and tells the app that the user edited
/// its text to `text`, whose revision is `revision`, with the UTF-16 code units from `start` to
/// `end` selected, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_text_changed<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	revision: jint, text: JString<'local>, start: jint, end: jint,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let text = text.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let node = NodeId(node.cast_unsigned());
			let attached = main.attached(attachment);
			attached.tree.measure_again(node);
			let attachment = attached.id;
			main.send(HostEvent::TextChanged {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node,
				revision: revision.cast_unsigned(),
				text,
				selection: start.cast_unsigned()..end.cast_unsigned(),
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that the user selected the UTF-16 code units from `start` to `end` of the text of
/// the text input `node`, whose revision is `revision`, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_selection_changed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	revision: jint, start: jint, end: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::SelectionChanged {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			revision: revision.cast_unsigned(),
			selection: start.cast_unsigned()..end.cast_unsigned(),
		});
	});
}

/// Tells the app that the user submitted `text`, whose revision is `revision`, in the text input
/// `node` when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_submit<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	revision: jint, text: JString<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let text = text.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::Submit {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node: NodeId(node.cast_unsigned()),
				revision: revision.cast_unsigned(),
				text,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that the method that `request` called returned `value`, which is JSON.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_reply<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, value: JString<'local>,
) {
	send_text(env, &value, |value| HostEvent::Reply {
		request: RequestId(request.cast_unsigned()),
		value,
	});
}

/// Tells the app that the stream that `request` opened emitted `value`, which is JSON.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_stream_item<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, value: JString<'local>,
) {
	send_text(env, &value, |value| HostEvent::StreamItem {
		request: RequestId(request.cast_unsigned()),
		value,
	});
}

/// Tells the app that the stream that `request` opened has ended.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_stream_ended<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong,
) {
	MAIN_THREAD.with_borrow(|main| {
		main.send(HostEvent::StreamEnded {
			request: RequestId(request.cast_unsigned()),
		});
	});
}

/// Tells the app that `request` asked for a method or a stream that is not registered as `name`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_not_registered<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, name: JString<'local>,
) {
	send_text(env, &name, |name| HostEvent::RequestFailed {
		request: RequestId(request.cast_unsigned()),
		error: HostError::NotRegistered(name),
	});
}

/// Tells the app that `request` failed for want of an Activity.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_no_activity<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong,
) {
	MAIN_THREAD.with_borrow(|main| {
		main.send(HostEvent::RequestFailed {
			request: RequestId(request.cast_unsigned()),
			error: HostError::NoActivity,
		});
	});
}

/// Tells the app that `request` failed with `exception`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_request_failed<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, exception: JString<'local>,
) {
	send_text(env, &exception, |exception| HostEvent::RequestFailed {
		request: RequestId(request.cast_unsigned()),
		error: HostError::Failed(exception),
	});
}

/// Makes `call` of the method that the app registered as `name` with `arguments`, which are JSON. The
/// app is started if it does not run.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_call_app<'local>(
	mut env: EnvUnowned<'local>, class: JClass<'local>, call: jlong, name: JString<'local>,
	arguments: JString<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let event = HostEvent::MethodCalled {
			call: AppCallId(call.cast_unsigned()),
			name: name.try_to_string(env)?,
			arguments: arguments.try_to_string(env)?,
		};
		MAIN_THREAD.with_borrow_mut(|main| {
			main.start(env, &class)?;
			main.send(event);
			Ok(())
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Has the app drop what answers `call`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_cancel_app_call<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, call: jlong,
) {
	MAIN_THREAD.with_borrow(|main| {
		main.send(HostEvent::CallCancelled {
			call: AppCallId(call.cast_unsigned()),
		});
	});
}

fn send_text(mut env: EnvUnowned<'_>, text: &JString<'_>, event: impl FnOnce(String) -> HostEvent) {
	env.with_env_no_catch(|env| -> Result<()> {
		let event = event(text.try_to_string(env)?);
		MAIN_THREAD.with_borrow(|main| main.send(event));
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Records that the view of the image node `node` shows an image `width` by `height` of its own
/// pixels, and returns whether that changes the node's size, so that the host is to lay its views
/// out again.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_image_size<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, width: jfloat,
	height: jfloat,
) -> jboolean {
	MAIN_THREAD.with_borrow_mut(|main| {
		let node = NodeId(node.cast_unsigned());
		let size = Size { width, height };
		main.attached(attachment).tree.set_image_size(node, size)
	})
}

/// Records that what the view of the native view node `node` shows has changed size, so that the
/// next layout measures the node again.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_measure_again<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let node = NodeId(node.cast_unsigned());
		main.attached(attachment).tree.measure_again(node);
	});
}

/// Lays the node `node` out with `value` for the layout prop whose id is `prop`, a length in the
/// unit whose code is `tag`, as [`LayoutTree::show`] does: until a batch sets the prop or resets
/// it. The host then lays its views out again.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_show_layout<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, prop: jint,
	tag: jint, value: jfloat,
) {
	let id = u16::try_from(prop)
		.ok()
		.and_then(PropId::from_code)
		.expect("the host has the props of the wire version it checked when it loaded");
	let length = u8::try_from(tag)
		.ok()
		.and_then(|tag| Length::from_code(tag, value))
		.expect("the host has the units of the wire version it checked when it loaded");
	let definite = || match length {
		Length::Dp(dp) => DefiniteLength::Dp(dp),
		Length::Fraction(fraction) => DefiniteLength::Fraction(fraction),
		Length::Auto => panic!("the host shows no auto {id:?}"),
	};
	let dp = || match length {
		Length::Dp(dp) => dp,
		Length::Fraction(_) | Length::Auto => panic!("the host shows {id:?} in dp"),
	};
	let prop = match id {
		PropId::Width => Prop::Width(length),
		PropId::Height => Prop::Height(length),
		PropId::PaddingTop => Prop::PaddingTop(definite()),
		PropId::PaddingRight => Prop::PaddingRight(definite()),
		PropId::PaddingBottom => Prop::PaddingBottom(definite()),
		PropId::PaddingLeft => Prop::PaddingLeft(definite()),
		PropId::MarginTop => Prop::MarginTop(length),
		PropId::MarginRight => Prop::MarginRight(length),
		PropId::MarginBottom => Prop::MarginBottom(length),
		PropId::MarginLeft => Prop::MarginLeft(length),
		PropId::ColumnGap => Prop::ColumnGap(definite()),
		PropId::RowGap => Prop::RowGap(definite()),
		PropId::BorderTopWidth => Prop::BorderTopWidth(dp()),
		PropId::BorderRightWidth => Prop::BorderRightWidth(dp()),
		PropId::BorderBottomWidth => Prop::BorderBottomWidth(dp()),
		PropId::BorderLeftWidth => Prop::BorderLeftWidth(dp()),
		_ => panic!("the host shows only the layout props that a transition moves, not {id:?}"),
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		main.attached(attachment)
			.tree
			.show(NodeId(node.cast_unsigned()), prop);
	});
}

/// Returns each prop that a frame has had show another value since the last call, in the order
/// they changed, or null if there is none: one that a batch stopped from following a frame shows
/// its own value, and one whose length a layout resolved shows that length. Each is the id of its
/// node and then the prop's id and its value, as a `SetProps` op has them.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_frame_lengths<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
) -> JByteArray<'local> {
	env.with_env_no_catch(|env| -> Result<JByteArray<'local>> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let followed = &mut main.attached(attachment).followed;
			if followed.is_empty() {
				return Ok(JByteArray::default());
			}
			let shown = env.byte_array_from_slice(followed)?;
			followed.clear();
			Ok(shown)
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns the range of each driven value whose range follows a frame and changed since the last
/// call, or null if there is none: the value's id, the node whose scrolls move it, and then the
/// length in dp, a little-endian `u32`, `u32` and `f32` each. The value is kept from 0 to the
/// length, or from the length to 0.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_value_ranges<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
) -> JByteArray<'local> {
	env.with_env_no_catch(|env| -> Result<JByteArray<'local>> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let ranged = &mut main.attached(attachment).ranged;
			if ranged.is_empty() {
				return Ok(JByteArray::default());
			}
			let taken = env.byte_array_from_slice(ranged)?;
			ranged.clear();
			Ok(taken)
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Writes to `followed` that `node` shows `prop`, a prop that follows a frame, as
/// [`native_frame_lengths`] gives it.
fn write_followed(followed: &mut Vec<u8>, node: NodeId, prop: Prop<'static>) {
	followed.extend_from_slice(&node.0.to_le_bytes());
	prop.write_entry(followed);
}

/// Returns how much of each pixel the SVG `document` covers once it is scaled until it is `width`
/// pixels wide, one byte a pixel, row by row from the top. The number of rows follows from the
/// SVG's proportions. Returns null, and logs why, if the document cannot be shown at that width.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_svg_mask<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, document: JString<'local>, width: jint,
) -> JByteArray<'local> {
	env.with_env_no_catch(|env| -> Result<JByteArray<'local>> {
		let document = document.try_to_string(env)?;
		match svg_renderer::mask(&document, width.cast_unsigned()) {
			Ok(mask) => env.byte_array_from_slice(&mask),
			Err(error) => {
				log::error!("failed to render an SVG {width} pixels wide: {error:?}");
				Ok(JByteArray::default())
			}
		}
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns the bytes of the encoded image that the app has in memory at `uri`, or null if it shows
/// none there. Any thread can call this.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_image_bytes<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, uri: JString<'local>,
) -> JByteArray<'local> {
	env.with_env_no_catch(|env| -> Result<JByteArray<'local>> {
		let uri = uri.try_to_string(env)?;
		match image_location::read_encoded(&uri) {
			Some(image) => env.byte_array_from_slice(&image.bytes),
			None => Ok(JByteArray::default()),
		}
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns the frame at `index` of the decoded image that the app has in memory at `uri`, as
/// [`image_location::read_frame`] gives it, or null if the app shows none there or it has no such
/// frame. Any thread can call this.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_image_frame<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, uri: JString<'local>, index: jint,
) -> JIntArray<'local> {
	env.with_env_no_catch(|env| -> Result<JIntArray<'local>> {
		let uri = uri.try_to_string(env)?;
		let index = usize::try_from(index).expect("the host counts the frames from zero");
		let Some(frame) = image_location::read_frame(&uri, index) else {
			return Ok(JIntArray::default());
		};
		let array = env.new_int_array(frame.len())?;
		array.set_region(env, 0, &frame)?;
		Ok(array)
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Lays the tree out in `width` by `height` pixels, either of which is NaN for an unbounded axis,
/// and writes the x, y, width and height of each node it lays out to `frames` at four times the
/// node's id. The nodes that show the rows of a list are not laid out.
///
/// Text, native views and text inputs are measured as [`measure`] says. Each node that scrolls is
/// given the size of what it has to show with `host.scrollContent(node, width, height)`, and each
/// native view and text input how far in from the edges of its frame what it holds goes with
/// `host.insets(node, left, top, right, bottom)`. The props that follow the frames it lays out
/// and show another value are kept for [`native_frame_lengths`].
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_layout<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, width: jfloat,
	height: jfloat, host: JObject<'local>, frames: JFloatArray<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let attached = main.attached(attachment);
			let bound = |length: f32| (!length.is_nan()).then_some(length);
			let available = Size {
				width: bound(width),
				height: bound(height),
			};
			attached.tree.compute(available, |node, constraints| {
				measure(env, &host, node, constraints)
					.expect("`GpuiView.measureNode` does not throw")
			});
			attached.report(env, &host, &frames)
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Lays out `row`, a node that shows a row of a list, and the nodes in it, in a space `across`
/// pixels long across the list and as long along it as what the row shows. The host is told of the
/// layout as [`native_layout`] tells it. Returns the length in pixels that the row and its margins
/// take along the list.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_layout_row<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, row: jint,
	across: jfloat, host: JObject<'local>, frames: JFloatArray<'local>,
) -> jfloat {
	env.with_env_no_catch(|env| -> Result<jfloat> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let attached = main.attached(attachment);
			let row = NodeId(row.cast_unsigned());
			let along = attached.tree.compute_row(row, across, |node, constraints| {
				measure(env, &host, node, constraints)
					.expect("`GpuiView.measureNode` does not throw")
			});
			attached.report(env, &host, &frames)?;
			Ok(along)
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

impl Attached {
	/// Tells `host` of the last layout: the frame of each node it laid out goes to `frames`, the
	/// size of what each of those that scroll has to show to `host.scrollContent`, and the insets
	/// of each native view and text input to `host.insets`. The props that follow the frames it
	/// laid out and show another value are kept for [`native_frame_lengths`], and the ranges of
	/// driven values that follow them and changed for [`native_value_ranges`].
	fn report(
		&mut self, env: &mut Env<'_>, host: &JObject<'_>, frames: &JFloatArray<'_>,
	) -> Result<()> {
		let followed = &mut self.followed;
		self.tree
			.resolve_frame_lengths(|node, prop| write_followed(followed, node, prop));
		let ranged = &mut self.ranged;
		self.tree.resolve_value_ranges(|value, reader, length| {
			ranged.extend_from_slice(&value.0.to_le_bytes());
			ranged.extend_from_slice(&reader.0.to_le_bytes());
			ranged.extend_from_slice(&length.to_le_bytes());
		});

		for (node, frame) in self.tree.frames() {
			let at = 4 * usize::try_from(node.0).expect("a `u32` fits in a `usize` here");
			if self.frames.len() < at + 4 {
				self.frames.resize(at + 4, 0.);
			}
			self.frames[at..at + 4].copy_from_slice(&[frame.x, frame.y, frame.width, frame.height]);
		}
		// The host reads the frame of a node at the node's id, so it is given every frame and
		// not the ones that changed, which are scattered.
		frames.set_region(env, 0, &self.frames)?;

		for (node, size) in self.tree.content_sizes() {
			env.call_method(host, jni_str!("scrollContent"), jni_sig!("(IFF)V"), &[
				JValue::Int(node.0.cast_signed()),
				JValue::Float(size.width),
				JValue::Float(size.height),
			])?;
		}
		for (node, insets) in self.tree.insets() {
			env.call_method(host, jni_str!("insets"), jni_sig!("(IFFFF)V"), &[
				JValue::Int(node.0.cast_signed()),
				JValue::Float(insets.left),
				JValue::Float(insets.top),
				JValue::Float(insets.right),
				JValue::Float(insets.bottom),
			])?;
		}
		Ok(())
	}
}

/// The modes of Android's `View.MeasureSpec`.
const EXACTLY: jint = 0x4000_0000;
const AT_MOST: jint = 0x8000_0000_u32.cast_signed();
const UNSPECIFIED: jint = 0;

/// Measures the text, native view or text input node `node` with
/// `host.measureNode(node, widthMode, width, heightMode, height)`, which is given a mode of
/// `View.MeasureSpec` and a length in pixels for each axis, and packs the width and the height it
/// returns as two floats in a long.
fn measure(
	env: &mut Env<'_>, host: &JObject<'_>, node: NodeId, constraints: Size<Constraint>,
) -> Result<Size<f32>> {
	let spec = |constraint: Constraint| match constraint {
		Constraint::Exactly(length) => (EXACTLY, length),
		Constraint::AtMost(length) => (AT_MOST, length),
		// Android has no mode for as small as a view can be. A text that is measured without a
		// width is not broken, as GPUI breaks text to fit a width and never to be as narrow as it
		// can.
		Constraint::MinContent | Constraint::MaxContent => (UNSPECIFIED, 0.),
	};
	let (width_mode, width) = spec(constraints.width);
	let (height_mode, height) = spec(constraints.height);
	let packed = env
		.call_method(host, jni_str!("measureNode"), jni_sig!("(IIFIF)J"), &[
			JValue::Int(node.0.cast_signed()),
			JValue::Int(width_mode),
			JValue::Float(width),
			JValue::Int(height_mode),
			JValue::Float(height),
		])
		.and_then(JValueOwned::j)?
		.cast_unsigned();
	let float = |bits: u64| {
		let bits = u32::try_from(bits & 0xffff_ffff).expect("masked to 32 bits");
		f32::from_bits(bits)
	};
	Ok(Size {
		width: float(packed >> 32),
		height: float(packed),
	})
}
