use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_android_layout::{Constraint, Insets, LayoutTree, MeasureCache, Size};
use gpui_android_wire::{
	AccessibilityAction, AttachmentId, BatchReader, BatchSeq, ClickSource, DefiniteLength,
	ImageLoad, Length, NodeId, PointerAction, PointerPhase, PointerTool, Prop, PropId, ValueId,
	WIRE_VERSION,
};
use jni::errors::{Result, ThrowRuntimeExAndDefault};
use jni::objects::{
	Global, JByteArray, JByteBuffer, JClass, JFloatArray, JIntArray, JLongArray, JMethodID,
	JObject, JString,
};
use jni::signature::{Primitive, ReturnType};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{Env, EnvUnowned, JValue, jni_mangle, jni_sig, jni_str};

use crate::android::android_key::{AndroidKey, modifiers};
use crate::android::environment::PackedLocaleStrings;
use crate::android::runtime::app_thread::{self, AppThread};
use crate::android::runtime::buffers::DirectBuffer;
use crate::android::{
	AppCallId, CustomAction, DragEnded, DragReleased, Environment, HostError, HostEvent, KeyClaims,
	KeyId, LayoutDirection, ListScrollState, Pointer, PointerButtons, PointerEvent, PointerSample,
	RangeAction, RequestId, SelectionLayout, Settled, SystemPalette, WindowInsets,
};
use crate::{
	Bounds, Corners, Edges, KeyDownEvent, KeyUpEvent, Pixels, WindowAppearance, image_location,
	point, px, size,
};

thread_local! {
	// Android calls every native here that uses this on the main thread.
	static MAIN_THREAD: RefCell<MainThread> = const {
		RefCell::new(MainThread {
			app: None,
			gpui_view: None,
			attachments: 0,
			attached: Vec::new(),
			keys: 0,
		})
	};
}

/// Cached `GpuiView` JNI method IDs, kept valid by `_class`'s global ref.
struct GpuiViewMethods {
	_class: Global<JClass<'static>>,
	measure_node: JMethodID,
}

struct MainThread {
	/// The app thread, once [`start`](Self::start) has started it.
	app: Option<AppThread>,
	/// Cached `GpuiView` method IDs for layout callbacks.
	gpui_view: Option<GpuiViewMethods>,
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

	/// Starts the app thread, unless it runs, and updates its ADPF frame period when positive.
	/// `class` is the Kotlin `Bridge`.
	fn start(
		&mut self, env: &mut Env<'_>, class: &JClass<'_>, frame_period_nanos: jlong,
	) -> Result<()> {
		if let Some(app) = &self.app {
			if frame_period_nanos > 0 {
				app.frame_period_nanos
					.store(frame_period_nanos, Ordering::Relaxed);
			}
			return Ok(());
		}
		self.app = Some(app_thread::start(env, class, frame_period_nanos)?);
		Ok(())
	}

	/// Returns the cached `GpuiView.measureNode` method ID, resolving it once on first layout.
	fn measure_node_method(&mut self, env: &mut Env<'_>, host: &JObject<'_>) -> Result<JMethodID> {
		if let Some(methods) = &self.gpui_view {
			return Ok(methods.measure_node);
		}
		let class = env.get_object_class(host)?;
		let measure_node =
			env.get_method_id(&class, jni_str!("measureNode"), jni_sig!("(IIFIF)J"))?;
		let global = env.new_global_ref(&class)?;
		self.gpui_view = Some(GpuiViewMethods {
			_class: global,
			measure_node,
		});
		Ok(measure_node)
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
	measure_cache: MeasureCache,
	/// Shared direct float buffer (`4 * nodeId` floats in native endianness) written directly
	/// during layout.
	frames: Option<DirectBuffer>,
	/// Shared direct byte buffer carrying packed scroll/insets/range/frame-length layout results.
	results: Option<DirectBuffer>,
	/// Reusable staging buffer for packed layout results; also retains an overflow payload until
	/// the host registers a grown `results` buffer.
	report_buf: Vec<u8>,
	/// The props that follow frames whose values changed since the host last drained them.
	followed: Vec<u8>,
	/// The driven values whose ranges follow frames and changed since the host last drained them.
	ranged: Vec<u8>,
	/// Cached locale strings from attach (or an environment update that replaced them).
	locale_strings: PackedLocaleStrings,
}

#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_wire_version<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>) -> jint {
	WIRE_VERSION.cast_signed()
}

/// Starts the app thread if it is not running yet, with `frame_period_nanos` as its initial ADPF
/// target work duration.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_start<'local>(
	mut env: EnvUnowned<'local>, class: JClass<'local>, frame_period_nanos: jlong,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		MAIN_THREAD.with_borrow_mut(|main| main.start(env, &class, frame_period_nanos))
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// What a host tells of its view and the screen the view is on, in pixels, as Kotlin's
/// `Environment.pack` writes it.
struct Screen {
	width: f32,
	height: f32,
	density: f32,
	font_scale: f32,
	/// How many times as long as its own an animation takes, or 0 while animations are off.
	duration_scale: f32,
	/// How many milliseconds UI with controls that hides itself stays at least, as the user or an
	/// accessibility service asked, or 0 where none asked.
	interactive_timeout: i32,
	/// How many milliseconds UI with only text or icons that hides itself stays at least, or 0.
	non_interactive_timeout: i32,
	/// Whether a touch exploration service, such as a screen reader, is on.
	touch_exploration: bool,
	/// How far the system bars and the display cutout cover the view at each edge.
	safe_area: Insets,
	status_bars: Edges<f32>,
	navigation_bars: Edges<f32>,
	display_cutout: Edges<f32>,
	system_gestures: Edges<f32>,
	/// How far the keyboard covers the view, up from its bottom.
	ime: Edges<f32>,
	/// How far the system bars and the display cutout cover the view at each edge while the bars
	/// are shown, whether or not they are.
	stable: Edges<f32>,
	/// The radius of the display's rounded corner at each corner of the window, or 0 where it
	/// reaches none.
	corner_radii: Corners<f32>,
	/// The platform's preferred dialog width, `config_prefDialogWidth`, or 0 where it has none by that
	/// name.
	dialog_width: f32,
	appearance: WindowAppearance,
	/// The direction the host lays its view out in.
	layout_direction: LayoutDirection,
	is_24_hour_format: bool,
	contrast: f32,
	font_weight_adjustment: i32,
	first_day_of_week: u8,
	today: i64,
	palette: Option<Box<SystemPalette>>,
	/// The locale strings, or `None` when the host's locales are those it last gave them for.
	strings: Option<PackedLocaleStrings>,
}

impl Screen {
	/// The screen that `bytes` holds: little-endian numbers in the order of [`Screen`]'s fields,
	/// with a byte for each `bool` and a byte that is 1 for a dark appearance and for right to left,
	/// each edge's insets from the top round to the left, and each corner's radius from the top
	/// left round to the bottom left. The palette is an `i32` count of `i32` colors, as the host's
	/// `systemPalette` reads them, and the locale strings an `i32` length of the bytes that
	/// [`PackedLocaleStrings::decode`] reads, each count -1 for `None`.
	///
	/// # Panics
	///
	/// Panics if `bytes` holds less or more than that.
	fn decode(bytes: &[u8]) -> Self {
		let mut packed = Packed(bytes);
		let screen = Self {
			width: packed.f32(),
			height: packed.f32(),
			density: packed.f32(),
			font_scale: packed.f32(),
			duration_scale: packed.f32(),
			interactive_timeout: packed.i32(),
			non_interactive_timeout: packed.i32(),
			touch_exploration: packed.bool(),
			safe_area: {
				let edges = packed.edges();
				Insets {
					top: edges.top,
					right: edges.right,
					bottom: edges.bottom,
					left: edges.left,
				}
			},
			status_bars: packed.edges(),
			navigation_bars: packed.edges(),
			display_cutout: packed.edges(),
			system_gestures: packed.edges(),
			ime: packed.edges(),
			stable: packed.edges(),
			corner_radii: Corners {
				top_left: packed.f32(),
				top_right: packed.f32(),
				bottom_right: packed.f32(),
				bottom_left: packed.f32(),
			},
			dialog_width: packed.f32(),
			appearance: if packed.bool() {
				WindowAppearance::Dark
			} else {
				WindowAppearance::Light
			},
			layout_direction: if packed.bool() {
				LayoutDirection::RightToLeft
			} else {
				LayoutDirection::LeftToRight
			},
			is_24_hour_format: packed.bool(),
			contrast: packed.f32(),
			font_weight_adjustment: packed.i32(),
			first_day_of_week: packed.take::<1>()[0],
			today: packed.i64(),
			palette: packed.count().map(|count| {
				let argb: Vec<i32> = (0..count).map(|_| packed.i32()).collect();
				Box::new(SystemPalette::from_argb(&argb))
			}),
			strings: packed
				.count()
				.map(|len| PackedLocaleStrings::decode(packed.bytes(len))),
		};
		assert!(
			packed.0.is_empty(),
			"the host packs {} bytes past the environment",
			packed.0.len()
		);
		screen
	}

	fn environment(self, strings: &PackedLocaleStrings) -> Environment {
		let dp = |pixels: f32| px(pixels / self.density);
		let edges = |edges: Edges<f32>| edges.map(|&inset| dp(inset));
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
			window_insets: WindowInsets {
				status_bars: edges(self.status_bars),
				navigation_bars: edges(self.navigation_bars),
				display_cutout: edges(self.display_cutout),
				system_gestures: edges(self.system_gestures),
				ime: edges(self.ime),
				stable: edges(self.stable),
			},
			display_corner_radii: self.corner_radii.map(|&radius| dp(radius)),
			preferred_dialog_width: if self.dialog_width > 0. {
				dp(self.dialog_width)
			} else {
				Environment::default().preferred_dialog_width
			},
			appearance: self.appearance,
			contrast: self.contrast,
			font_weight_adjustment: self.font_weight_adjustment,
			is_24_hour_format: self.is_24_hour_format,
			system_palette: self.palette,
			layout_direction: self.layout_direction,
			locales: strings.locales.clone(),
			host_strings: strings.host_strings.clone(),
			host_calendar: strings
				.calendar_names
				.to_host_calendar(self.first_day_of_week, self.today),
		}
	}
}

/// The bytes of a [`Screen`] that are not read yet.
struct Packed<'a>(&'a [u8]);

impl<'a> Packed<'a> {
	fn take<const N: usize>(&mut self) -> [u8; N] {
		let (taken, rest) = self
			.0
			.split_first_chunk::<N>()
			.expect("the host packs each field of the environment");
		self.0 = rest;
		*taken
	}

	fn bytes(&mut self, len: usize) -> &'a [u8] {
		let (taken, rest) = self
			.0
			.split_at_checked(len)
			.expect("the host packs all the bytes that it counts");
		self.0 = rest;
		taken
	}

	fn bool(&mut self) -> bool {
		self.take::<1>()[0] != 0
	}

	fn f32(&mut self) -> f32 {
		f32::from_le_bytes(self.take())
	}

	fn i32(&mut self) -> i32 {
		i32::from_le_bytes(self.take())
	}

	fn i64(&mut self) -> i64 {
		i64::from_le_bytes(self.take())
	}

	/// A count, or `None` where the host packs -1 for none.
	fn count(&mut self) -> Option<usize> {
		match self.i32() {
			-1 => None,
			count => Some(usize::try_from(count).expect("the host packs no count below -1")),
		}
	}

	fn edges(&mut self) -> Edges<f32> {
		Edges {
			top: self.f32(),
			right: self.f32(),
			bottom: self.f32(),
			left: self.f32(),
		}
	}
}

/// The duration of `millis` milliseconds, which the host reads as the longer of a timeout and 0.
fn millis(millis: i32) -> Duration {
	Duration::from_millis(u64::try_from(millis).expect("the host reads no timeout below 0"))
}

/// Attaches a host that shows the window called `window`, or the one with no name if that is null,
/// and whose view and screen `environment` holds as [`native_environment`] takes it. Returns the id
/// of the new attachment, which each native that is of one host takes first.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_attach<'local>(
	mut env: EnvUnowned<'local>, class: JClass<'local>, window: JString<'local>,
	environment: JByteArray<'local>, frame_period_nanos: jlong,
) -> jint {
	env.with_env_no_catch(|env| -> Result<jint> {
		let mut screen = Screen::decode(&env.convert_byte_array(&environment)?);
		let locale_strings = screen
			.strings
			.take()
			.expect("`Bridge.nativeAttach` always packs the locale strings");
		let window = if window.is_null() {
			None
		} else {
			Some(window.try_to_string(env)?.into())
		};
		MAIN_THREAD.with_borrow_mut(|main| {
			main.start(env, &class, frame_period_nanos)?;
			main.attachments = main
				.attachments
				.checked_add(1)
				.expect("fewer than 2^32 activities attach in the life of a process");
			let id = AttachmentId(main.attachments);
			let mut tree = LayoutTree::new(screen.density);
			tree.set_safe_area(screen.safe_area);
			tree.set_keyboard(screen.ime.bottom);
			let environment = screen.environment(&locale_strings);
			main.attached.push(Attached {
				id,
				tree,
				measure_cache: MeasureCache::new(),
				frames: None,
				results: None,
				report_buf: Vec::new(),
				followed: Vec::new(),
				ranged: Vec::new(),
				locale_strings,
			});
			main.send(HostEvent::Attached {
				attachment: id,
				window,
				environment: Box::new(environment),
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

/// Registers the direct `ByteBuffer` backing `GpuiView`'s `frames` `FloatBuffer` for `attachment`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_set_frames_buffer<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
	buffer: JByteBuffer<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let direct = DirectBuffer::from_java(env, &buffer)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			main.attached(attachment).frames = Some(direct);
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Registers the direct `ByteBuffer` carrying packed layout results for `attachment`, flushing any
/// staged overflow payload into it immediately.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_set_results_buffer<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
	buffer: JByteBuffer<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let direct = DirectBuffer::from_java(env, &buffer)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attached = main.attached(attachment);
			attached.results = Some(direct);
			attached.flush_report();
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Checks the checked-out direct batch in `slot` of `len` bytes, which is written for `attachment`,
/// and takes its layout props. Returns whether pending frame-following props or value ranges need
/// draining via [`native_drain_followed`].
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_apply<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, slot: jint, len: jint,
) -> jboolean {
	let slot = usize::try_from(slot).expect("batch slot index is non-negative");
	let len = usize::try_from(len).expect("batch byte length is non-negative");
	MAIN_THREAD.with_borrow_mut(|main| {
		let MainThread { app, attached, .. } = main;
		let batches = &app
			.as_ref()
			.expect("the host applies no batch before the app thread starts")
			.batches;
		let id = AttachmentId(attachment.cast_unsigned());
		let Attached {
			id,
			tree,
			followed,
			ranged,
			..
		} = attached
			.iter_mut()
			.find(|entry| entry.id == id)
			.expect("the host calls this only while it is attached");
		batches.with_checked_out(slot, len, |bytes| {
			let reader = BatchReader::new(bytes).expect("the engine writes batches that decode");
			assert_eq!(
				reader.header().attachment,
				*id,
				"the host applies only a batch written for its own attachment"
			);
			tree.apply_stream(reader)
				.expect("the engine writes batches that leave one well-formed tree");
			tree.unfollow_frame_lengths(|node, prop| write_followed(followed, node, prop));
		});
		!followed.is_empty() || !ranged.is_empty()
	})
}

#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_applied<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, slot: jint,
) {
	let slot = usize::try_from(slot).expect("batch slot index is non-negative");
	MAIN_THREAD.with_borrow_mut(|main| {
		main.app().batches.release(slot);
		let attachment = main.attached(attachment).id;
		let seq = BatchSeq(seq.cast_unsigned());
		main.send(HostEvent::Applied { attachment, seq });
	});
}

/// Returns a checked-out batch slot to the pool when the host drops a batch without applying it.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_release_batch<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>, slot: jint) {
	let slot = usize::try_from(slot).expect("batch slot index is non-negative");
	MAIN_THREAD.with_borrow(|main| {
		main.app().batches.release(slot);
	});
}

/// Tells the app that `source`, the code of a [`ClickSource`], clicked the view of `node` when
/// `seq` was the last batch applied, at (`x`, `y`) in the host's view, in dp, with Android's `meta`
/// state, as the last of `count` clicks in a row.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_click<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	source: jint, x: jfloat, y: jfloat, meta: jint, count: jint,
) {
	let source = click_source(source);
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Click {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			source,
			x,
			y,
			modifiers: modifiers(meta),
			click_count: count.cast_unsigned(),
		});
	});
}

/// Tells the app that `source`, the code of a [`ClickSource`], made a long press on the view of
/// `node` when `seq` was the last batch applied, with a finger or a mouse that came down at (`x`,
/// `y`) in the host's view, in dp, if it is one of them.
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

/// Tells the app that the user gave the text input `node` an item of content, which `uri` reads
/// and whose MIME type is `mime_type`, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_receive_content<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	uri: JString<'local>, mime_type: JString<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let uri = uri.try_to_string(env)?;
		let mime_type = mime_type.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::ReceiveContent {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node: NodeId(node.cast_unsigned()),
				uri,
				mime_type,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that the user chose the action `action`, by its index among the text's selection
/// actions, of the selection menu of the text `node` for the selection from `start` to `end`, in
/// UTF-16 code units, when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_selection_action<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	action: jint, start: jint, end: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::SelectionAction {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			action: action.cast_unsigned(),
			start: start.cast_unsigned(),
			end: end.cast_unsigned(),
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

/// Tells the app that the list `node` started to scroll as `state` says, which is a
/// `RecyclerView` scroll state, or stopped, when `seq` was the last batch applied.
///
/// # Panics
///
/// Panics if `state` is not one of `RecyclerView`'s three scroll states.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_scroll_state<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	state: jint,
) {
	let state = match state {
		0 => ListScrollState::Idle,
		1 => ListScrollState::Dragging,
		2 => ListScrollState::Settling,
		_ => panic!("a list's scroll state is 0, 1 or 2, as RecyclerView's are, not {state}"),
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListScrollState {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			state,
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

/// Tells the app that a touch went down and came up on the overlay `node` that blocks what is
/// beneath it and on none of its children, or went down outside the overlay `node` that does not,
/// when `seq` was the last batch applied. `source` is the code of the [`ClickSource`] that touched,
/// and (`x`, `y`) where it was in the host's view, in dp, with Android's `meta` state.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_outside_click<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	source: jint, x: jfloat, y: jfloat, meta: jint,
) {
	let source = click_source(source);
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::OutsideClick {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			source,
			x,
			y,
			modifiers: modifiers(meta),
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

/// Tells the app that an accessibility service asked for the custom action at `index`, labelled
/// `label`, of the view of `node` when `seq` was the last batch applied.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_custom_action<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	index: jint, label: JString<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let label = label.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::CustomAction {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node: NodeId(node.cast_unsigned()),
				action: CustomAction {
					index: usize::try_from(index).expect("the host reports an action by its index"),
					label: label.into(),
				},
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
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

/// Tells the app that the text `node` is laid out in the `lines` lines that are shown of it, which
/// are `width` by `height` dp, up to `visible_end` of the text, in UTF-16 code units, with some of
/// it hidden if `truncated`, when `seq` was the last batch applied. The node is `node_width` device
/// pixels wide, and the inline images that their images give their widths are `image_widths` wide.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_text_laid_out<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	width: jfloat, height: jfloat, lines: jint, visible_end: jint, truncated: jboolean,
	node_width: jint, image_widths: JIntArray<'local>,
) {
	let image_widths = env
		.with_env_no_catch(|env| -> Result<Vec<jint>> {
			let mut widths = vec![0; image_widths.len(env)?];
			image_widths.get_region(env, 0, &mut widths)?;
			Ok(widths)
		})
		.resolve::<ThrowRuntimeExAndDefault>();
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::TextLayout {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			width,
			height,
			lines: lines.cast_unsigned(),
			visible_end: visible_end.cast_unsigned(),
			truncated,
			node_width: node_width.cast_unsigned(),
			image_widths: image_widths.into_iter().map(jint::cast_unsigned).collect(),
		});
	});
}

/// Tells the app that the host drew the cursor and the selected letters of the text input `node` in
/// `boxes` when `seq` was the last batch applied. Each box is four numbers in dp: its place from the
/// top of the input and the edge that the layout direction starts at, and its size. The first is the
/// cursor's if `has_cursor`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_selection_laid_out<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	has_cursor: jboolean, boxes: JFloatArray<'local>,
) {
	let numbers = env
		.with_env_no_catch(|env| -> Result<Vec<jfloat>> {
			let mut numbers = vec![0.; boxes.len(env)?];
			boxes.get_region(env, 0, &mut numbers)?;
			Ok(numbers)
		})
		.resolve::<ThrowRuntimeExAndDefault>();
	let mut boxes = numbers
		.as_chunks::<4>()
		.0
		.iter()
		.map(|&[x, y, width, height]| {
			Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
		});
	let layout = SelectionLayout {
		cursor: has_cursor.then(|| boxes.next()).flatten(),
		selection: boxes.collect(),
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::SelectionLayout {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: NodeId(node.cast_unsigned()),
			layout,
		});
	});
}

/// Tells the app that the pointer went through `phase`, the code of a [`PointerPhase`], at
/// (`x`, `y`) dp in the host's view when `seq` was the last batch applied. `node` is the node
/// the phase is reported on, or -1 for none, and `under` the nodes that a pointer that goes down is in
/// the bounds of.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_pointer<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	phase: jint, under: JIntArray<'local>, x: jfloat, y: jfloat,
) {
	let phase = u8::try_from(phase)
		.ok()
		.and_then(PointerPhase::from_code)
		.expect("the host has the pointer phases of the wire version it checked when it loaded");
	env.with_env_no_catch(|env| -> Result<()> {
		let mut nodes = vec![0; under.len(env)?];
		under.get_region(env, 0, &mut nodes)?;
		let under = nodes.into_iter().map(|node| NodeId(node.cast_unsigned()));
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::Pointer {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node: (node != -1).then(|| NodeId(node.cast_unsigned())),
				phase,
				under: under.collect(),
				x,
				y,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that a pointer over the view of `node` did `action`, the code of a
/// [`PointerAction`], when `seq` was the last batch applied. `pointer` is the id of the pointer that
/// it is of, `time` when it happened in nanoseconds, `buttons` and `meta` Android's button and meta
/// state, and `scroll_x` and `scroll_y` how far a scroll scrolled. For each pointer, `ids` holds its
/// id and the code of its [`PointerTool`], and `values` where it is in dp, its pressure, its tilt and
/// its orientation. After those of all the pointers, `values` has the same of all of them at each
/// of the times `history` before this one, from the oldest to the newest.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_raw_pointer<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	action: jint, time: jlong, pointer: jint, buttons: jint, meta: jint, scroll_x: jfloat,
	scroll_y: jfloat, ids: JIntArray<'local>, values: JFloatArray<'local>,
	history: JLongArray<'local>,
) {
	let action = u8::try_from(action)
		.ok()
		.and_then(PointerAction::from_code)
		.expect("the host has the pointer actions of the wire version it checked when it loaded");
	env.with_env_no_catch(|env| -> Result<()> {
		let mut codes = vec![0; ids.len(env)?];
		ids.get_region(env, 0, &mut codes)?;
		let mut numbers = vec![0.; values.len(env)?];
		values.get_region(env, 0, &mut numbers)?;
		let mut times = vec![0; history.len(env)?];
		history.get_region(env, 0, &mut times)?;
		let codes = codes.as_chunks::<2>().0;
		let (now, before) = numbers.as_chunks::<5>().0.split_at(codes.len());
		let pointers = codes.iter().zip(now).enumerate().map(
			|(index, (&[id, tool], &[x, y, pressure, tilt, orientation]))| Pointer {
				id: id.cast_unsigned(),
				tool: u8::try_from(tool)
					.ok()
					.and_then(PointerTool::from_code)
					.expect("the host passes a tool it does not know as `Unknown`"),
				position: point(px(x), px(y)),
				pressure,
				tilt,
				orientation,
				history: times
					.iter()
					.zip(before.chunks_exact(codes.len()))
					.map(|(&time, pointers)| {
						let [x, y, pressure, tilt, orientation] = pointers[index];
						PointerSample {
							time: uptime(time),
							position: point(px(x), px(y)),
							pressure,
							tilt,
							orientation,
						}
					})
					.collect(),
			},
		);
		let event = PointerEvent {
			action,
			time: uptime(time),
			pointer_id: pointer.cast_unsigned(),
			pointers: pointers.collect(),
			buttons: PointerButtons(buttons.cast_unsigned()),
			modifiers: modifiers(meta),
			scroll_delta: point(scroll_x, scroll_y),
		};
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::RawPointer {
				attachment,
				seq: BatchSeq(seq.cast_unsigned()),
				node: NodeId(node.cast_unsigned()),
				event,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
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

/// Tells the app where the view of `node`, which scrolls, is laid out in the window, how far it
/// scrolls and where its children are while it is at its start.
///
/// `numbers` holds the left, top, width and height in dp of the view, how far it scrolls left and
/// up, and then the left, top, width and height of each child, NaN for an overlay. The left is from
/// the right of the window in a right-to-left layout.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_scroll_layout<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint,
	numbers: JFloatArray<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let mut read = vec![0.; numbers.len(env)?];
		numbers.get_region(env, 0, &mut read)?;
		let (&[x, y, width, height, max_x, max_y], children) = read
			.split_first_chunk()
			.expect("the numbers start with the view's bounds and how far it scrolls");
		let (children, _) = children.as_chunks::<4>();
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::ScrollLayout {
				attachment,
				node: NodeId(node.cast_unsigned()),
				bounds: bounds([x, y, width, height]),
				max_offset: point(px(max_x), px(max_y)),
				children: children.iter().map(|&frame| laid_out(frame)).collect(),
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// The bounds at the left, top, width and height in dp.
fn bounds([x, y, width, height]: [f32; 4]) -> Bounds<Pixels> {
	Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

/// The bounds that the host gives as `frame`, NaN for something that it has not laid out.
fn laid_out(frame: [f32; 4]) -> Option<Bounds<Pixels>> {
	(!frame[0].is_nan()).then(|| bounds(frame))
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
/// code of an [`ImageLoad`], with the image's `width` and `height` once it is loaded and the
/// `error` that it failed with, as [`HostEvent::ImageLoad`] has them.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_image_load<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint,
	source: JString<'local>, load: jint, width: jint, height: jint, error: JString<'local>,
) {
	let load = u8::try_from(load)
		.ok()
		.and_then(ImageLoad::from_code)
		.expect("the host has the image loads of the wire version it checked when it loaded");
	env.with_env_no_catch(|env| -> Result<()> {
		let source = source.try_to_string(env)?;
		let error = error.try_to_string(env)?;
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::ImageLoad {
				attachment,
				node: NodeId(node.cast_unsigned()),
				source,
				load,
				width: width.cast_unsigned(),
				height: height.cast_unsigned(),
				error,
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that the host wants a node for each of the rows from `start` up to `end` of
/// the list `node`, which it has as it is after the splice that gave it `version`. Tells it nothing
/// of rows before the first, as `RecyclerView.NO_POSITION` is.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_range<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint, version: jint,
	start: jint, end: jint,
) {
	let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(end)) else {
		return;
	};
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::ListRange {
			attachment,
			node: NodeId(node.cast_unsigned()),
			version: version.cast_unsigned(),
			start,
			end,
		});
	});
}

/// Tells the app that the list `node`, which the host has as it is after the splice that gave it
/// `version`, has the rows from `first` up to `end` in sight with the top of the row `first`
/// `offset` dp above the top of the list, whether the list is at its start, whether its rows are
/// longer than it and whether the end of the last is at its end, and whether it follows its end.
/// Tells it nothing of rows before the first, as `RecyclerView.NO_POSITION` is.
///
/// `frames` holds the left, top, width and height in dp of the list in the window, and then of
/// each row from `first` up to `end`, NaN for a row that the host has yet to lay out. The left is
/// from the right of the window in a right-to-left layout.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_list_scroll<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, node: jint,
	version: jint, first: jint, end: jint, offset: jfloat, at_start: jboolean,
	scrollable: jboolean, at_end: jboolean, following: jboolean, frames: JFloatArray<'local>,
) {
	let (Ok(first), Ok(end)) = (u32::try_from(first), u32::try_from(end)) else {
		return;
	};
	env.with_env_no_catch(|env| -> Result<()> {
		let in_sight = end
			.checked_sub(first)
			.expect("the rows the host has in sight end no earlier than they start");
		let in_sight = usize::try_from(in_sight).expect("a list has fewer than 2^31 rows");
		let mut numbers = vec![0.; 4 * (1 + in_sight)];
		frames.get_region(env, 0, &mut numbers)?;
		let (frames, _) = numbers.as_chunks::<4>();
		let (&list, rows) = frames
			.split_first()
			.expect("the numbers hold the list's bounds");
		MAIN_THREAD.with_borrow_mut(|main| {
			let attachment = main.attached(attachment).id;
			main.send(HostEvent::ListScroll {
				attachment,
				node: NodeId(node.cast_unsigned()),
				version: version.cast_unsigned(),
				first,
				end,
				offset,
				at_start,
				at_end: scrollable.then_some(at_end),
				following,
				bounds: bounds(list),
				rows: rows.iter().map(|&row| laid_out(row)).collect(),
			});
		});
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
}

/// Tells the app that input focus moved to the view of `node`, or to none of the host's views if
/// it is -1, when `seq` was the last batch applied. `elsewhere` is whether another view of the
/// Activity has it.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_focus_changed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, seq: jint, node: jint,
	elsewhere: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::FocusChanged {
			attachment,
			seq: BatchSeq(seq.cast_unsigned()),
			node: (node != -1).then(|| NodeId(node.cast_unsigned())),
			elsewhere,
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

/// Tells the app that the finger let go of the driven value `value` at `velocity`, in its numbers
/// a second, for it to settle at `target`, on the snap point at `snap` if it is not -1, or that its
/// drag was cancelled with the finger down.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_drag_released<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, value: jint, snap: jint,
	target: jfloat, velocity: jfloat, cancelled: jboolean,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::DragReleased {
			attachment,
			value: ValueId(value.cast_unsigned()),
			released: DragReleased {
				snap: usize::try_from(snap).ok(),
				target,
				velocity,
				cancelled,
			},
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

/// Tells the app that the host's view and the screen it is on are as `environment` holds them,
/// as [`Screen::decode`] reads it: in pixels, with each x that crosses this bridge from the right,
/// each right and left swapped with it, where the host shows the mirror image of the layout. The
/// locale strings are left out when the locales are unchanged since attach. `frame_period_nanos` is
/// the display's refresh period in nanoseconds.
///
/// Returns whether that pads a node differently, which is when the host lays its views out again.
/// A host whose density, font scale, layout direction or locales change attaches again instead.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_environment<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
	environment: JByteArray<'local>, frame_period_nanos: jlong,
) -> jboolean {
	env.with_env_no_catch(|env| -> Result<jboolean> {
		let mut screen = Screen::decode(&env.convert_byte_array(&environment)?);
		let updated_strings = screen.strings.take();
		Ok(MAIN_THREAD.with_borrow_mut(|main| {
			if frame_period_nanos > 0 {
				main.app()
					.frame_period_nanos
					.store(frame_period_nanos, Ordering::Relaxed);
			}
			let attached = main.attached(attachment);
			if let Some(locale_strings) = updated_strings {
				attached.locale_strings = locale_strings;
			}
			let padded_anew = attached.tree.set_safe_area(screen.safe_area);
			let environment = screen.environment(&attached.locale_strings);
			let attachment = attached.id;
			main.send(HostEvent::Environment {
				attachment,
				environment: Box::new(environment),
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

/// Tells the app that the host has laid out and drawn what it was sent.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_drawn<'local>(_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint) {
	MAIN_THREAD.with_borrow_mut(|main| {
		let attachment = main.attached(attachment).id;
		main.send(HostEvent::Drawn { attachment });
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
		main.send(HostEvent::Frame {
			attachment,
			time: uptime(time),
		});
	});
}

/// The time that Android gives as `nanoseconds` on the clock of `System.nanoTime`, which counts from
/// boot, so that it is never negative.
fn uptime(nanoseconds: jlong) -> Duration {
	Duration::from_nanos(nanoseconds.cast_unsigned())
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

/// Tells the app that the method that `request` called returned `value`, a `ByteArray`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_reply_bytes<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, value: JByteArray<'local>,
) {
	send_bytes(env, &value, |value| HostEvent::BytesReply {
		request: RequestId(request.cast_unsigned()),
		value,
	});
}

/// Tells the app that the stream that `request` opened emitted `value`, a `ByteArray`.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_stream_item_bytes<'local>(
	env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, value: JByteArray<'local>,
) {
	send_bytes(env, &value, |value| HostEvent::BytesStreamItem {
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

/// Tells the app that `request` failed with a `HostCallException` of `code` and `message`, and of
/// `details`, the JSON of a `JSONObject`, unless that is null.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_request_coded<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, request: jlong, code: JString<'local>,
	message: JString<'local>, details: JString<'local>,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let details = if details.is_null() {
			None
		} else {
			Some(details.try_to_string(env)?)
		};
		let error = HostError::Coded {
			code: code.try_to_string(env)?,
			message: message.try_to_string(env)?,
			details,
		};
		let request = RequestId(request.cast_unsigned());
		MAIN_THREAD.with_borrow(|main| main.send(HostEvent::RequestFailed { request, error }));
		Ok(())
	})
	.resolve::<ThrowRuntimeExAndDefault>();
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
			main.start(env, &class, 0)?;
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

fn send_bytes(
	mut env: EnvUnowned<'_>, bytes: &JByteArray<'_>, event: impl FnOnce(Vec<u8>) -> HostEvent,
) {
	env.with_env_no_catch(|env| -> Result<()> {
		let event = event(env.convert_byte_array(bytes)?);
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

/// Drains any pending value ranges and frame-following prop changes into the attachment's direct
/// results buffer.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_drain_followed<'local>(
	_env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint,
) {
	MAIN_THREAD.with_borrow_mut(|main| {
		main.attached(attachment).drain_followed_report();
	});
}

/// Writes to `followed` that `node` shows `prop`, a prop that follows a frame.
fn write_followed(followed: &mut Vec<u8>, node: NodeId, prop: Prop<'static>) {
	followed.extend_from_slice(&node.0.to_le_bytes());
	prop.write_entry(followed);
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
/// writes the frame of each laid-out node directly into the shared frames buffer at four times the
/// node's id, and packs scroll content sizes and insets into the shared results buffer. Returns
/// whether pending frame-following props or value ranges need draining via
/// [`native_drain_followed`].
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_layout<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, width: jfloat,
	height: jfloat, host: JObject<'local>,
) -> jboolean {
	env.with_env_no_catch(|env| -> Result<jboolean> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let measure_node = main.measure_node_method(env, &host)?;
			let attached = main.attached(attachment);
			let bound = |length: f32| (!length.is_nan()).then_some(length);
			let available = Size {
				width: bound(width),
				height: bound(height),
			};
			let Attached {
				tree,
				measure_cache,
				..
			} = attached;
			tree.compute_measured(available, |node, constraints| {
				measure_cache.measure(node, constraints, |id, constraints| {
					measure(env, &host, measure_node, id, constraints)
						.expect("`GpuiView.measureNode` does not throw")
				})
			});
			Ok(attached.report_layout())
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

/// Lays out `row`, a node that shows a row of a list, and the nodes in it, in a space `across`
/// pixels long across the list and as long along it as what the row shows. Writes only the row's
/// laid-out frames into the shared frames buffer and packs scroll content sizes, insets, value
/// ranges, and frame-following prop changes into the shared results buffer. Returns the length in
/// pixels that the row and its margins take along the list.
#[jni_mangle("io.github.namecallfilter.gpui.Bridge")]
pub fn native_layout_row<'local>(
	mut env: EnvUnowned<'local>, _class: JClass<'local>, attachment: jint, row: jint,
	across: jfloat, host: JObject<'local>,
) -> jfloat {
	env.with_env_no_catch(|env| -> Result<jfloat> {
		MAIN_THREAD.with_borrow_mut(|main| {
			let measure_node = main.measure_node_method(env, &host)?;
			let attached = main.attached(attachment);
			let row = NodeId(row.cast_unsigned());
			let Attached {
				tree,
				measure_cache,
				..
			} = attached;
			let along = tree.compute_row_measured(row, across, |node, constraints| {
				measure_cache.measure(node, constraints, |id, constraints| {
					measure(env, &host, measure_node, id, constraints)
						.expect("`GpuiView.measureNode` does not throw")
				})
			});
			attached.report_row();
			Ok(along)
		})
	})
	.resolve::<ThrowRuntimeExAndDefault>()
}

const VALUE_RANGE_ENTRY_BYTES: usize = 3 * size_of::<u32>();

impl Attached {
	/// Updates the shared frames buffer for the last full layout, resolves frame lengths and value
	/// ranges into `followed`/`ranged` (kept for `onLayout`), packs scroll content sizes and insets
	/// into the shared results buffer, and returns whether `followed` or `ranged` is non-empty.
	fn report_layout(&mut self) -> bool {
		self.resolve_and_write_frames();
		self.report_buf.clear();
		let has_scroll_or_insets = write_scroll_and_insets(&mut self.report_buf, &self.tree);
		if !has_scroll_or_insets {
			self.report_buf.clear();
		}
		self.flush_report();
		!self.followed.is_empty() || !self.ranged.is_empty()
	}

	/// Updates the shared frames buffer for the laid-out list row only, and packs scroll content
	/// sizes, insets, value ranges, and frame-following prop changes into the shared results buffer
	/// in one pass.
	fn report_row(&mut self) {
		self.resolve_and_write_frames();
		self.report_buf.clear();
		let has_scroll_or_insets = write_scroll_and_insets(&mut self.report_buf, &self.tree);
		let has_followed =
			write_followed_and_ranges(&mut self.report_buf, &mut self.ranged, &mut self.followed);
		if !has_scroll_or_insets && !has_followed {
			self.report_buf.clear();
		}
		self.flush_report();
	}

	/// Packs pending `ranged` and `followed` into the shared results buffer and clears them.
	fn drain_followed_report(&mut self) {
		self.report_buf.clear();
		let has_followed =
			write_followed_and_ranges(&mut self.report_buf, &mut self.ranged, &mut self.followed);
		if !has_followed {
			self.report_buf.clear();
		}
		self.flush_report();
	}

	fn resolve_and_write_frames(&mut self) {
		let followed = &mut self.followed;
		self.tree
			.resolve_frame_lengths(|node, prop| write_followed(followed, node, prop));
		let ranged = &mut self.ranged;
		self.tree.resolve_value_ranges(|value, reader, length| {
			ranged.extend_from_slice(&value.0.to_le_bytes());
			ranged.extend_from_slice(&reader.0.to_le_bytes());
			ranged.extend_from_slice(&length.to_le_bytes());
		});

		let frames = self
			.frames
			.as_mut()
			.expect("host registers the direct frames buffer on attach");
		for (node, frame) in self.tree.frames() {
			let at = 4 * usize::try_from(node.0).expect("a `u32` fits in a `usize` here");
			frames.write_frame(at, [frame.x, frame.y, frame.width, frame.height]);
		}
	}

	fn flush_report(&mut self) {
		let results = self
			.results
			.as_mut()
			.expect("host registers the direct results buffer on attach");
		if self.report_buf.is_empty() {
			results.write_i32_le(0, 0);
			return;
		}
		let payload_len =
			i32::try_from(self.report_buf.len()).expect("packed layout report fits in i32");
		if size_of::<i32>() + self.report_buf.len() <= results.len() {
			results.write_i32_le(0, payload_len);
			results.write_bytes(size_of::<i32>(), &self.report_buf);
			self.report_buf.clear();
		} else {
			// Signal the required byte length negatively; the host grows the buffer and calls
			// `native_set_results_buffer`, which flushes `self.report_buf` into it.
			results.write_i32_le(0, -payload_len);
		}
	}
}

fn write_scroll_and_insets(out: &mut Vec<u8>, tree: &LayoutTree) -> bool {
	let scroll_count_at = out.len();
	out.extend_from_slice(&0_u32.to_le_bytes());
	let mut scroll_count = 0_u32;
	for (node, size) in tree.content_sizes() {
		scroll_count += 1;
		out.extend_from_slice(&node.0.to_le_bytes());
		out.extend_from_slice(&size.width.to_le_bytes());
		out.extend_from_slice(&size.height.to_le_bytes());
	}
	out[scroll_count_at..scroll_count_at + 4].copy_from_slice(&scroll_count.to_le_bytes());

	let insets_count_at = out.len();
	out.extend_from_slice(&0_u32.to_le_bytes());
	let mut insets_count = 0_u32;
	for (node, insets) in tree.insets() {
		insets_count += 1;
		out.extend_from_slice(&node.0.to_le_bytes());
		out.extend_from_slice(&insets.left.to_le_bytes());
		out.extend_from_slice(&insets.top.to_le_bytes());
		out.extend_from_slice(&insets.right.to_le_bytes());
		out.extend_from_slice(&insets.bottom.to_le_bytes());
	}
	out[insets_count_at..insets_count_at + 4].copy_from_slice(&insets_count.to_le_bytes());
	scroll_count > 0 || insets_count > 0
}

fn write_followed_and_ranges(
	out: &mut Vec<u8>, ranged: &mut Vec<u8>, followed: &mut Vec<u8>,
) -> bool {
	let range_count =
		u32::try_from(ranged.len() / VALUE_RANGE_ENTRY_BYTES).expect("range count fits in u32");
	out.extend_from_slice(&range_count.to_le_bytes());
	out.extend_from_slice(ranged);
	ranged.clear();

	let followed_len = u32::try_from(followed.len()).expect("followed byte length fits in u32");
	out.extend_from_slice(&followed_len.to_le_bytes());
	out.extend_from_slice(followed);
	followed.clear();
	range_count > 0 || followed_len > 0
}

/// The modes of Android's `View.MeasureSpec`.
const EXACTLY: jint = 0x4000_0000;
const AT_MOST: jint = 0x8000_0000_u32.cast_signed();
const UNSPECIFIED: jint = 0;

/// Measures the text, native view or text input node `node` with the cached
/// `host.measureNode(node, widthMode, width, heightMode, height)` method ID, which is given a mode
/// of `View.MeasureSpec` and a length in pixels for each axis, and packs the width and the height
/// it returns as two floats in a long.
fn measure(
	env: &mut Env<'_>, host: &JObject<'_>, measure_node: JMethodID, node: NodeId,
	constraints: Size<Constraint>,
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
	let args = [
		JValue::Int(node.0.cast_signed()).as_jni(),
		JValue::Int(width_mode).as_jni(),
		JValue::Float(width).as_jni(),
		JValue::Int(height_mode).as_jni(),
		JValue::Float(height).as_jni(),
	];
	// SAFETY: `measure_node` was looked up on `GpuiView` with signature `(IIFIF)J`, matching
	// `args` and `ReturnType::Primitive(Primitive::Long)`, and `GpuiView`'s class global ref is
	// kept alive in `MAIN_THREAD`.
	let packed = unsafe {
		env.call_method_unchecked(
			host,
			measure_node,
			ReturnType::Primitive(Primitive::Long),
			&args,
		)?
	}
	.j()?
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
