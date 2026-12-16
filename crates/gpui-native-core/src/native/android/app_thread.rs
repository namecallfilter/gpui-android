use std::borrow::Cow;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::fd::{FromRawFd as _, OwnedFd};
use std::sync::Arc;
use std::time::Duration;
use std::{iter, panic, process, thread};

use android_logger::Config;
use anyhow::{Context as _, bail};
use jni::errors::Error;
use jni::objects::{Global, JByteArray, JClass, JObjectArray, JString};
use jni::{JValue, JavaVM, jni_sig, jni_str};
use log::LevelFilter;
use parking_lot::Mutex;

use crate::ClipboardItem;
use crate::native::android::panic_report;
use crate::native::android::turn_times::TurnTimes;
use crate::native::{
	self, Clipboard, ContentFiles, EventSender, Fonts, Host, HostRequest, KeyClaims, KeyId,
};

// SAFETY: `#[gpui::native::main]` is what defines this symbol, as a safe function of this signature.
unsafe extern "Rust" {
	safe fn gpui_native_android_main();
}

/// The Kotlin `Bridge` class, as the app thread reaches it, and as the app's text system and the
/// content files it opens reach it from any thread.
#[derive(Clone)]
struct Bridge {
	vm: JavaVM,
	class: Arc<Global<JClass<'static>>>,
	turns: Arc<TurnTimes>,
	key_claims: Arc<Mutex<KeyClaims>>,
}

impl Host for Bridge {
	fn submit(&mut self, batch: Vec<u8>) {
		self.vm
			.attach_current_thread(|env| {
				let batch = env.byte_array_from_slice(&batch)?;
				env.call_static_method(&*self.class, jni_str!("submit"), jni_sig!("([B)V"), &[
					JValue::Object(&batch),
				])
				.map(drop)
			})
			.expect("`Bridge.submit` only posts the batch to the main thread");
	}

	fn request(&mut self, request: HostRequest) {
		self.vm
			.attach_current_thread(|env| {
				let mut tell = |method, signature, id: u64, texts: &[&str]| {
					let texts = texts
						.iter()
						.map(|text| env.new_string(text))
						.collect::<Result<Vec<_>, _>>()?;
					let id = iter::once(JValue::Long(id.cast_signed()));
					let arguments: Vec<_> = id
						.chain(texts.iter().map(|text| JValue::Object(text)))
						.collect();
					env.call_static_method(&*self.class, method, signature, &arguments)
						.map(drop)
				};
				let one_text = jni_sig!("(JLjava/lang/String;)V");
				let two_texts = jni_sig!("(JLjava/lang/String;Ljava/lang/String;)V");
				match request {
					HostRequest::Call {
						request,
						name,
						arguments,
					} => tell(jni_str!("call"), two_texts, request.0, &[name, &arguments]),
					HostRequest::OpenStream {
						request,
						name,
						arguments,
					} => tell(jni_str!("openStream"), two_texts, request.0, &[
						name, &arguments,
					]),
					HostRequest::Cancel { request } => {
						tell(jni_str!("cancel"), jni_sig!("(J)V"), request.0, &[])
					}
					HostRequest::Reply { call, value } => {
						tell(jni_str!("replyToCall"), one_text, call.0, &[&value])
					}
					HostRequest::Fail { call, error } => {
						tell(jni_str!("failCall"), one_text, call.0, &[&error])
					}
				}
			})
			.expect("`Bridge` only posts the request to the main thread");
	}

	fn claim_keys(&mut self, claims: KeyClaims) {
		*self.key_claims.lock() = claims;
	}

	fn key_answered(&mut self, key: KeyId, used: bool) {
		self.vm
			.attach_current_thread(|env| {
				env.call_static_method(&*self.class, jni_str!("keyAnswered"), jni_sig!("(IZ)V"), &[
					JValue::Int(key.0.cast_signed()),
					JValue::Bool(used),
				])
				.map(drop)
			})
			.expect("`Bridge.keyAnswered` only posts the answer to the main thread");
	}

	fn turn_took(&mut self, took: Duration) {
		self.turns.add(took);
	}

	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(self.clone())
	}

	fn clipboard(&self) -> Box<dyn Clipboard> {
		Box::new(self.clone())
	}

	fn content_files(&self) -> Arc<dyn ContentFiles> {
		Arc::new(self.clone())
	}
}

impl ContentFiles for Bridge {
	fn open(&self, uri: &str) -> io::Result<File> {
		let fd = self
			.vm
			.attach_current_thread(|env| {
				let uri = env.new_string(uri)?;
				env.call_static_method(
					&*self.class,
					jni_str!("openContent"),
					jni_sig!("(Ljava/lang/String;)I"),
					&[JValue::Object(&uri)],
				)?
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
				let clip = env
					.call_static_method(
						&*self.class,
						jni_str!("readClipboard"),
						jni_sig!("()[Ljava/lang/String;"),
						&[],
					)?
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
		let text = item
			.text()
			.expect("an item has an entry, and every entry is a string");
		self.vm
			.attach_current_thread(|env| {
				let text = env.new_string(text)?;
				let metadata = match item.metadata() {
					Some(metadata) => env.new_string(metadata)?,
					None => JString::null(),
				};
				env.call_static_method(
					&*self.class,
					jni_str!("writeClipboard"),
					jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
					&[JValue::Object(&text), JValue::Object(&metadata)],
				)
				.map(drop)
			})
			.unwrap_or_else(|error: Error| log::error!("the clipboard took no text: {error}"));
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
				let unread = env
					.call_static_method(
						&*self.class,
						jni_str!("addFonts"),
						jni_sig!("([[B)Ljava/lang/String;"),
						&[JValue::Object(&array)],
					)?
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
}

/// Starts the app thread. `class` is the Kotlin `Bridge`.
pub(super) fn start(vm: JavaVM, class: Global<JClass<'static>>) -> AppThread {
	android_logger::init_once(
		Config::default()
			.with_max_level(LevelFilter::Info)
			.with_tag("gpui"),
	);
	let class = Arc::new(class);
	let (panic_vm, panic_class) = (vm.clone(), Arc::clone(&class));
	panic::set_hook(Box::new(move |panic| {
		log::error!("{panic}");
		panic_report::report(&panic_vm, &panic_class, panic);
		process::abort();
	}));

	let (sender, queue) = native::event_queue();
	let turns = Arc::new(TurnTimes::default());
	let app_turns = Arc::clone(&turns);
	let key_claims = Arc::new(Mutex::new(KeyClaims::Only(Vec::new())));
	let app_key_claims = Arc::clone(&key_claims);
	thread::Builder::new()
		.name("gpui-app".to_owned())
		.spawn(move || {
			native::connect(
				Bridge {
					vm,
					class,
					turns: app_turns,
					key_claims: app_key_claims,
				},
				queue,
			);
			gpui_native_android_main();
			panic!("the function marked `#[gpui::native::main]` returned without running an app");
		})
		.expect("the process can start one more thread");
	AppThread {
		events: sender,
		turns,
		key_claims,
	}
}
