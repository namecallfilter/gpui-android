use std::borrow::Cow;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;
use std::{mem, panic, process, thread};

use android_logger::Config;
use anyhow::{Context as _, bail};
use jni::errors::{Error, Result};
use jni::objects::{
	Global, JByteArray, JByteBuffer, JClass, JObjectArray, JStaticMethodID, JString,
};
use jni::signature::{Primitive, ReturnType};
use jni::sys::jint;
use jni::{Env, JValue, JavaVM, jni_sig, jni_str};
use log::LevelFilter;
use parking_lot::Mutex;

use crate::ClipboardItem;
use crate::android::runtime::buffers::{BatchBuffer, BatchPool};
use crate::android::runtime::panic_report;
use crate::android::runtime::performance_hint::{
	self, DEFAULT_FRAME_PERIOD_NANOS, PerformanceHintSession,
};
use crate::android::runtime::turn_times::TurnTimes;
use crate::android::{
	self, Clipboard, ContentFiles, ContentMode, EventSender, Fonts, Host, HostRequest, KeyClaims,
	KeyId, TextLayouts,
};

// SAFETY: `#[gpui::android::main]` is what defines this symbol, as a safe function of this signature.
unsafe extern "Rust" {
	safe fn gpui_android_main();
}

/// Cached `Bridge` static method IDs, kept valid by `Bridge.class`'s global ref.
#[derive(Clone, Copy)]
struct BridgeMethods {
	submit: JStaticMethodID,
	allocate_batch_buffer: JStaticMethodID,
	key_answered: JStaticMethodID,
	call: JStaticMethodID,
	open_stream: JStaticMethodID,
	cancel: JStaticMethodID,
	reply_to_call: JStaticMethodID,
	fail_call: JStaticMethodID,
	open_content: JStaticMethodID,
	read_clipboard: JStaticMethodID,
	write_clipboard: JStaticMethodID,
	clipboard_mime_types: JStaticMethodID,
	add_fonts: JStaticMethodID,
	lay_out_text: JStaticMethodID,
}

impl BridgeMethods {
	fn resolve(env: &mut Env<'_>, class: &JClass<'_>) -> Result<Self> {
		let one_text = jni_sig!("(JLjava/lang/String;)V");
		let two_texts = jni_sig!("(JLjava/lang/String;Ljava/lang/String;)V");
		Ok(Self {
			submit: env.get_static_method_id(
				class,
				jni_str!("submit"),
				jni_sig!("(ILjava/nio/ByteBuffer;I)V"),
			)?,
			allocate_batch_buffer: env.get_static_method_id(
				class,
				jni_str!("allocateBatchBuffer"),
				jni_sig!("(I)Ljava/nio/ByteBuffer;"),
			)?,
			key_answered: env.get_static_method_id(
				class,
				jni_str!("keyAnswered"),
				jni_sig!("(IZ)V"),
			)?,
			call: env.get_static_method_id(class, jni_str!("call"), &two_texts)?,
			open_stream: env.get_static_method_id(class, jni_str!("openStream"), &two_texts)?,
			cancel: env.get_static_method_id(class, jni_str!("cancel"), jni_sig!("(J)V"))?,
			reply_to_call: env.get_static_method_id(class, jni_str!("replyToCall"), &one_text)?,
			fail_call: env.get_static_method_id(class, jni_str!("failCall"), &one_text)?,
			open_content: env.get_static_method_id(
				class,
				jni_str!("openContent"),
				jni_sig!("(Ljava/lang/String;Ljava/lang/String;)I"),
			)?,
			read_clipboard: env.get_static_method_id(
				class,
				jni_str!("readClipboard"),
				jni_sig!("()[Ljava/lang/String;"),
			)?,
			write_clipboard: env.get_static_method_id(
				class,
				jni_str!("writeClipboard"),
				jni_sig!("(Ljava/lang/String;Ljava/lang/String;Z)V"),
			)?,
			clipboard_mime_types: env.get_static_method_id(
				class,
				jni_str!("clipboardMimeTypes"),
				jni_sig!("()[Ljava/lang/String;"),
			)?,
			add_fonts: env.get_static_method_id(
				class,
				jni_str!("addFonts"),
				jni_sig!("([[B)Ljava/lang/String;"),
			)?,
			lay_out_text: env.get_static_method_id(
				class,
				jni_str!("layOutText"),
				jni_sig!("([B)[B"),
			)?,
		})
	}
}

/// The Kotlin `Bridge` class, as the app's text system, text layouts, clipboard and content files
/// reach it from any thread.
#[derive(Clone)]
struct Bridge {
	vm: JavaVM,
	class: Arc<Global<JClass<'static>>>,
	methods: BridgeMethods,
}

/// The host boundary owned exclusively by the `gpui-app` thread.
struct AppHost {
	bridge: Bridge,
	batches: Arc<BatchPool>,
	turns: Arc<TurnTimes>,
	key_claims: Arc<Mutex<KeyClaims>>,
	frame_period_nanos: Arc<AtomicI64>,
	performance_hint: Option<PerformanceHintSession>,
	submitted_batch: bool,
}

impl Host for AppHost {
	fn submit(&mut self, batch: Vec<u8>) {
		self.submitted_batch = true;
		self.bridge
			.vm
			.attach_current_thread(|env| {
				let len = jint::try_from(batch.len()).expect("wire batches are smaller than 2 GiB");
				let (slot, buffer) = self.batches.checkout(&batch, |capacity| {
					let capacity =
						jint::try_from(capacity).expect("batch buffer capacity fits in jint");
					let args = [JValue::Int(capacity).as_jni()];
					// SAFETY: `allocate_batch_buffer` matches `(I)Ljava/nio/ByteBuffer;` on `Bridge`,
					// whose class global ref is retained by `self.bridge.class`.
					let object = unsafe {
						env.call_static_method_unchecked(
							&*self.bridge.class,
							self.bridge.methods.allocate_batch_buffer,
							ReturnType::Object,
							&args,
						)?
					}
					.l()?;
					let java_buffer = env.cast_local::<JByteBuffer>(object)?;
					BatchBuffer::from_java(env, &java_buffer)
				})?;
				let slot = jint::try_from(slot).expect("active batch pool slot fits in jint");
				let args = [
					JValue::Int(slot).as_jni(),
					JValue::Object(buffer.java()).as_jni(),
					JValue::Int(len).as_jni(),
				];
				// SAFETY: `submit` matches `(ILjava/nio/ByteBuffer;I)V` on `Bridge`, whose class
				// global ref is retained by `self.bridge.class`.
				unsafe {
					env.call_static_method_unchecked(
						&*self.bridge.class,
						self.bridge.methods.submit,
						ReturnType::Primitive(Primitive::Void),
						&args,
					)
				}
				.map(drop)
			})
			.expect("`Bridge.submit` only posts the batch to the main thread");
	}

	fn request(&mut self, request: HostRequest) {
		self.bridge
			.vm
			.attach_current_thread(|env| {
				let void = ReturnType::Primitive(Primitive::Void);
				match request {
					HostRequest::Call {
						request,
						name,
						arguments,
					} => {
						let name = env.new_string(name)?;
						let arguments = env.new_string(&arguments)?;
						let args = [
							JValue::Long(request.0.cast_signed()).as_jni(),
							JValue::Object(&name).as_jni(),
							JValue::Object(&arguments).as_jni(),
						];
						// SAFETY: `call` matches `(JLjava/lang/String;Ljava/lang/String;)V` on `Bridge`.
						unsafe {
							env.call_static_method_unchecked(
								&*self.bridge.class,
								self.bridge.methods.call,
								void,
								&args,
							)
						}
						.map(drop)
					}
					HostRequest::OpenStream {
						request,
						name,
						arguments,
					} => {
						let name = env.new_string(name)?;
						let arguments = env.new_string(&arguments)?;
						let args = [
							JValue::Long(request.0.cast_signed()).as_jni(),
							JValue::Object(&name).as_jni(),
							JValue::Object(&arguments).as_jni(),
						];
						// SAFETY: `open_stream` matches `(JLjava/lang/String;Ljava/lang/String;)V` on `Bridge`.
						unsafe {
							env.call_static_method_unchecked(
								&*self.bridge.class,
								self.bridge.methods.open_stream,
								void,
								&args,
							)
						}
						.map(drop)
					}
					HostRequest::Cancel { request } => {
						let args = [JValue::Long(request.0.cast_signed()).as_jni()];
						// SAFETY: `cancel` matches `(J)V` on `Bridge`.
						unsafe {
							env.call_static_method_unchecked(
								&*self.bridge.class,
								self.bridge.methods.cancel,
								void,
								&args,
							)
						}
						.map(drop)
					}
					HostRequest::Reply { call, value } => {
						let value = env.new_string(&value)?;
						let args = [
							JValue::Long(call.0.cast_signed()).as_jni(),
							JValue::Object(&value).as_jni(),
						];
						// SAFETY: `reply_to_call` matches `(JLjava/lang/String;)V` on `Bridge`.
						unsafe {
							env.call_static_method_unchecked(
								&*self.bridge.class,
								self.bridge.methods.reply_to_call,
								void,
								&args,
							)
						}
						.map(drop)
					}
					HostRequest::Fail { call, error } => {
						let error = env.new_string(&error)?;
						let args = [
							JValue::Long(call.0.cast_signed()).as_jni(),
							JValue::Object(&error).as_jni(),
						];
						// SAFETY: `fail_call` matches `(JLjava/lang/String;)V` on `Bridge`.
						unsafe {
							env.call_static_method_unchecked(
								&*self.bridge.class,
								self.bridge.methods.fail_call,
								void,
								&args,
							)
						}
						.map(drop)
					}
				}
			})
			.expect("`Bridge` only posts the request to the main thread");
	}

	fn claim_keys(&mut self, claims: KeyClaims) {
		*self.key_claims.lock() = claims;
	}

	fn key_answered(&mut self, key: KeyId, used: bool) {
		self.bridge
			.vm
			.attach_current_thread(|env| {
				let args = [
					JValue::Int(key.0.cast_signed()).as_jni(),
					JValue::Bool(used).as_jni(),
				];
				// SAFETY: `key_answered` matches `(IZ)V` on `Bridge`.
				unsafe {
					env.call_static_method_unchecked(
						&*self.bridge.class,
						self.bridge.methods.key_answered,
						ReturnType::Primitive(Primitive::Void),
						&args,
					)
				}
				.map(drop)
			})
			.expect("`Bridge.keyAnswered` only posts the answer to the main thread");
	}

	fn turn_took(&mut self, took: Duration) {
		self.turns.add(took);
		if mem::take(&mut self.submitted_batch)
			&& let Some(session) = &mut self.performance_hint
		{
			session.report(took, self.frame_period_nanos.load(Ordering::Relaxed));
		}
	}

	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(self.bridge.clone())
	}

	fn clipboard(&self) -> Box<dyn Clipboard> {
		Box::new(self.bridge.clone())
	}

	fn text_layouts(&self) -> Arc<dyn TextLayouts> {
		Arc::new(self.bridge.clone())
	}

	fn content_files(&self) -> Arc<dyn ContentFiles> {
		Arc::new(self.bridge.clone())
	}
}

impl ContentFiles for Bridge {
	fn open(&self, uri: &str, mode: ContentMode) -> io::Result<File> {
		// The modes of `ContentResolver.openFileDescriptor`, which leaves what "w" does not write in the
		// file on some providers.
		let mode = match mode {
			ContentMode::Read => "r",
			ContentMode::Write => "wt",
			ContentMode::ReadWrite => "rw",
		};
		let fd = self
			.vm
			.attach_current_thread(|env| {
				let uri = env.new_string(uri)?;
				let mode = env.new_string(mode)?;
				let args = [
					JValue::Object(&uri).as_jni(),
					JValue::Object(&mode).as_jni(),
				];
				// SAFETY: `open_content` matches `(Ljava/lang/String;Ljava/lang/String;)I` on `Bridge`.
				unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.open_content,
						ReturnType::Primitive(Primitive::Int),
						&args,
					)?
				}
				.i()
			})
			.map_err(|error: Error| match error {
				Error::CaughtJavaException { name, msg, .. } => {
					let kind = match name.as_str() {
						"java.io.FileNotFoundException" => ErrorKind::NotFound,
						"java.lang.SecurityException" => ErrorKind::PermissionDenied,
						_ => ErrorKind::Other,
					};
					io::Error::new(kind, format!("{name}: {msg}"))
				}
				error => io::Error::other(error),
			})?;
		// SAFETY: `openContent` detached the descriptor from the `ParcelFileDescriptor` that had it, which
		// hands it over: nothing else uses or closes it.
		Ok(File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
	}
}

impl Clipboard for Bridge {
	fn read(&self) -> Option<ClipboardItem> {
		self.vm
			.attach_current_thread(|env| {
				// SAFETY: `read_clipboard` matches `()[Ljava/lang/String;` on `Bridge`.
				let clip = unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.read_clipboard,
						ReturnType::Array,
						&[],
					)?
				}
				.l()?;
				if clip.is_null() {
					return Ok(None);
				}
				let clip = env.cast_local::<JObjectArray<JString>>(clip)?;
				let text = clip.get_element(env, 0)?.try_to_string(env)?;
				let metadata = clip.get_element(env, 1)?;
				Ok(Some(if metadata.is_null() {
					ClipboardItem::new_string(text)
				} else {
					ClipboardItem::new_string_with_metadata(text, metadata.try_to_string(env)?)
				}))
			})
			.unwrap_or_else(|error: Error| {
				log::error!("the clipboard could not be read: {error}");
				None
			})
	}

	fn write(&self, item: ClipboardItem) {
		self.write_clip(&item, false);
	}

	fn write_sensitive(&self, item: ClipboardItem) {
		self.write_clip(&item, true);
	}

	fn mime_types(&self) -> Vec<String> {
		self.vm
			.attach_current_thread(|env| {
				// SAFETY: `clipboard_mime_types` matches `()[Ljava/lang/String;` on `Bridge`.
				let types = unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.clipboard_mime_types,
						ReturnType::Array,
						&[],
					)?
				}
				.l()?;
				let types = env.cast_local::<JObjectArray<JString>>(types)?;
				(0..types.len(env)?)
					.map(|index| types.get_element(env, index)?.try_to_string(env))
					.collect()
			})
			.unwrap_or_else(|error: Error| {
				log::error!("the clipboard's types could not be read: {error}");
				Vec::new()
			})
	}
}

impl Bridge {
	fn write_clip(&self, item: &ClipboardItem, sensitive: bool) {
		let text = item.text().unwrap_or_default();
		self.vm
			.attach_current_thread(|env| {
				let text = env.new_string(text)?;
				let metadata = match item.metadata() {
					Some(metadata) => env.new_string(metadata)?,
					None => JString::null(),
				};
				let args = [
					JValue::Object(&text).as_jni(),
					JValue::Object(&metadata).as_jni(),
					JValue::Bool(sensitive).as_jni(),
				];
				// SAFETY: `write_clipboard` matches `(Ljava/lang/String;Ljava/lang/String;Z)V` on
				// `Bridge`.
				unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.write_clipboard,
						ReturnType::Primitive(Primitive::Void),
						&args,
					)
				}
				.map(drop)
			})
			.unwrap_or_else(|error: Error| log::error!("the clipboard took no text: {error}"));
	}
}

impl TextLayouts for Bridge {
	fn lay_out(&self, request: &[u8]) -> Vec<u8> {
		self.vm
			.attach_current_thread(|env| {
				let request = env.byte_array_from_slice(request)?;
				let args = [JValue::Object(&request).as_jni()];
				// SAFETY: `lay_out_text` matches `([B)[B` on `Bridge`.
				let layout = unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.lay_out_text,
						ReturnType::Array,
						&args,
					)?
				}
				.l()?;
				let layout = env.cast_local::<JByteArray>(layout)?;
				env.convert_byte_array(&layout)
			})
			.unwrap_or_else(|error: Error| panic!("the host could not lay a text out: {error}"))
	}
}

impl Fonts for Bridge {
	fn add(&self, fonts: Vec<Cow<'static, [u8]>>) -> anyhow::Result<()> {
		let unread = self
			.vm
			.attach_current_thread(|env| {
				let array = JObjectArray::<JByteArray>::new(env, fonts.len(), JByteArray::null())?;
				for (index, font) in fonts.iter().enumerate() {
					let font = env.byte_array_from_slice(font)?;
					array.set_element(env, index, font)?;
				}
				let args = [JValue::Object(&array).as_jni()];
				// SAFETY: `add_fonts` matches `([[B)Ljava/lang/String;` on `Bridge`.
				let unread = unsafe {
					env.call_static_method_unchecked(
						&*self.class,
						self.methods.add_fonts,
						ReturnType::Object,
						&args,
					)?
				}
				.l()?;
				let unread = env.cast_local::<JString>(unread)?;
				if unread.is_null() {
					Ok(None)
				} else {
					unread.try_to_string(env).map(Some)
				}
			})
			.context("the host could not take the fonts")?;
		if let Some(unread) = unread {
			bail!(unread);
		}
		Ok(())
	}
}

/// The app thread, as the main thread reaches it.
pub(super) struct AppThread {
	pub(super) events: EventSender,
	pub(super) turns: Arc<TurnTimes>,
	/// The keys that the app could use.
	pub(super) key_claims: Arc<Mutex<KeyClaims>>,
	/// Pooled direct buffers shared with the app thread for zero-copy batch delivery.
	pub(super) batches: Arc<BatchPool>,
	/// The active display refresh period in nanoseconds, used as the ADPF target work duration.
	pub(super) frame_period_nanos: Arc<AtomicI64>,
}

/// Starts the app thread after resolving `Bridge`'s static JNI method IDs. `class` is the Kotlin
/// `Bridge`.
pub(super) fn start(
	env: &mut Env<'_>, class: &JClass<'_>, frame_period_nanos: i64,
) -> Result<AppThread> {
	let vm = env.get_java_vm()?;
	let methods = BridgeMethods::resolve(env, class)?;
	let class = Arc::new(env.new_global_ref(class)?);
	android_logger::init_once(
		Config::default()
			.with_max_level(LevelFilter::Info)
			.with_tag("gpui"),
	);
	let (panic_vm, panic_class) = (vm.clone(), Arc::clone(&class));
	panic::set_hook(Box::new(move |panic| {
		log::error!("{panic}");
		panic_report::report(&panic_vm, &panic_class, panic);
		process::abort();
	}));

	let (sender, queue) = android::event_queue();
	let turns = Arc::new(TurnTimes::default());
	let app_turns = Arc::clone(&turns);
	let key_claims = Arc::new(Mutex::new(KeyClaims::Only(Vec::new())));
	let app_key_claims = Arc::clone(&key_claims);
	let batches = Arc::new(BatchPool::default());
	let app_batches = Arc::clone(&batches);
	let initial_period = if frame_period_nanos > 0 {
		frame_period_nanos
	} else {
		DEFAULT_FRAME_PERIOD_NANOS
	};
	let frame_period_nanos = Arc::new(AtomicI64::new(initial_period));
	let app_frame_period = Arc::clone(&frame_period_nanos);
	thread::Builder::new()
		.name("gpui-app".to_owned())
		.spawn(move || {
			performance_hint::set_display_priority();
			let performance_hint = PerformanceHintSession::for_current_thread(
				app_frame_period.load(Ordering::Relaxed),
			);
			android::connect(
				AppHost {
					bridge: Bridge { vm, class, methods },
					batches: app_batches,
					turns: app_turns,
					key_claims: app_key_claims,
					frame_period_nanos: app_frame_period,
					performance_hint,
					submitted_batch: false,
				},
				queue,
			);
			gpui_android_main();
			panic!("the function marked `#[gpui::android::main]` returned without running an app");
		})
		.expect("the process can start one more thread");
	Ok(AppThread {
		events: sender,
		turns,
		key_claims,
		batches,
		frame_period_nanos,
	})
}
