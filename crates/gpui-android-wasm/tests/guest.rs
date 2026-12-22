//! The runtime with a real guest: the app of `fixtures/wasm`, built for `wasm32-unknown-unknown`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use gpui::android::{
	self, AppCallId, AppMethod, AttachmentId, BatchSeq, ClickSource, Clipboard, EventSender, Fonts,
	Host, HostEvent, HostMethod, HostRequest, KeyClaims, KeyId, NodeId, RequestId, RestoredState,
	SaveState,
};
use gpui::{ClipboardItem, KeyDownEvent, Keystroke, Modifiers};
use gpui_android_wasm::LoadModule;
use gpui_android_wire::{Batch, Op, Prop, PropChange};

/// The module of `fixtures/wasm`, built once for all the tests.
fn module() -> &'static Path {
	static MODULE: OnceLock<PathBuf> = OnceLock::new();
	MODULE.get_or_init(|| {
		let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
		// A target directory of its own, as the Cargo that runs the tests holds the lock of its own.
		let target = workspace.join("target/wasm-guests");
		let status = Command::new(env!("CARGO"))
			.current_dir(&workspace)
			.args([
				"build",
				"--package",
				"fixture_wasm",
				"--target",
				"wasm32-unknown-unknown",
				"--release",
				"--target-dir",
			])
			.arg(&target)
			.status()
			.expect("Cargo runs");
		assert!(
			status.success(),
			"the fixture builds for wasm32-unknown-unknown"
		);
		target.join("wasm32-unknown-unknown/release/fixture_wasm.wasm")
	})
}

/// What the runtime gave its host.
#[derive(Debug)]
enum Sent {
	Batch(Vec<u8>),
	Request(HostRequest),
	Keys,
	KeyAnswered { key: KeyId, used: bool },
}

struct Sink {
	sent: Sender<Sent>,
	device: Device,
}

impl Sink {
	fn send(&self, sent: Sent) {
		// A test that has ended takes nothing more.
		let _: Result<(), _> = self.sent.send(sent);
	}
}

impl Host for Sink {
	fn submit(&mut self, batch: Vec<u8>) {
		self.send(Sent::Batch(batch));
	}

	fn request(&mut self, request: HostRequest) {
		self.send(Sent::Request(request));
	}

	fn claim_keys(&mut self, _claims: KeyClaims) {
		self.send(Sent::Keys);
	}

	fn key_answered(&mut self, key: KeyId, used: bool) {
		self.send(Sent::KeyAnswered { key, used });
	}

	fn fonts(&self) -> Arc<dyn Fonts> {
		Arc::new(self.device.clone())
	}

	fn clipboard(&self) -> Box<dyn Clipboard> {
		Box::new(self.device.clone())
	}
}

/// The fonts that the host was given, and its clipboard, which the test reads and writes too.
#[derive(Clone, Default)]
struct Device {
	fonts: Arc<Mutex<Vec<Vec<u8>>>>,
	clipboard: Arc<Mutex<Option<ClipboardItem>>>,
}

impl Fonts for Device {
	fn add(&self, fonts: Vec<Cow<'static, [u8]>>) -> gpui::Result<()> {
		let mut added = self
			.fonts
			.lock()
			.expect("no test panics while it holds the fonts");
		added.extend(fonts.into_iter().map(Cow::into_owned));
		Ok(())
	}
}

impl Clipboard for Device {
	fn read(&self) -> Option<ClipboardItem> {
		self.clipboard
			.lock()
			.expect("no test panics while it holds the clipboard")
			.clone()
	}

	fn write(&self, item: ClipboardItem) {
		*self
			.clipboard
			.lock()
			.expect("no test panics while it holds the clipboard") = Some(item);
	}

	fn write_sensitive(&self, item: ClipboardItem) {
		let secret = item.text().map(|text| format!("sensitive {text}"));
		self.write(ClipboardItem::new_string(secret.unwrap_or_default()));
	}

	fn mime_types(&self) -> Vec<String> {
		let item = self.read();
		item.iter().map(|_| "text/plain".to_owned()).collect()
	}
}

/// The runtime on a thread of its own, as the host of one view sees it.
struct App {
	events: EventSender,
	sent: Receiver<Sent>,
	runtime: Option<JoinHandle<()>>,
	/// The requests that the runtime gave the host and the test has not taken.
	requests: Vec<HostRequest>,
	/// The id of the last call of the app's methods.
	calls: u64,
	attachment: AttachmentId,
	/// The last batch that the view applied.
	seq: BatchSeq,
	/// The node of each test tag that the view shows.
	tags: HashMap<String, NodeId>,
	/// The texts that the view has shown since it attached, in the order it showed them.
	shown: Vec<String>,
	/// Whether the app used each key that it answered for, in the order it answered.
	key_answers: Vec<(KeyId, bool)>,
	device: Device,
}

impl App {
	/// Starts the runtime, and loads the fixture's module.
	fn start() -> Self {
		let (events, queue) = android::event_queue();
		let (sink, sent) = mpsc::channel();
		let device = Device::default();
		let host = Sink {
			sent: sink,
			device: device.clone(),
		};
		let runtime = thread::spawn(move || {
			android::connect(host, queue);
			gpui_android_wasm::run();
		});
		let mut app = Self {
			device,
			events,
			sent,
			runtime: Some(runtime),
			requests: Vec::new(),
			calls: 0,
			attachment: AttachmentId(0),
			seq: BatchSeq(0),
			tags: HashMap::new(),
			shown: Vec::new(),
			key_answers: Vec::new(),
		};
		let load = app.load(module());
		assert_eq!(app.answer(load), Ok("null".to_owned()));
		app
	}

	fn send(&self, event: HostEvent) {
		self.events.send(event).expect("the runtime runs");
	}

	/// Calls the app's method `name` with `arguments`.
	fn call(&mut self, name: &str, arguments: String) -> AppCallId {
		self.calls += 1;
		let call = AppCallId(self.calls);
		self.send(HostEvent::MethodCalled {
			call,
			name: name.to_owned(),
			arguments,
		});
		call
	}

	/// Calls the app's method that loads the module at `path`.
	fn load(&mut self, path: &Path) -> AppCallId {
		let path = serde_json::to_string(path).expect("a path is JSON");
		self.call(LoadModule::NAME, format!(r#"{{"path":{path}}}"#))
	}

	/// Attaches a view, which the app renders anew.
	fn attach(&mut self) {
		self.attachment = AttachmentId(self.attachment.0 + 1);
		self.seq = BatchSeq(0);
		self.tags.clear();
		self.shown.clear();
		self.send(HostEvent::Attached {
			attachment: self.attachment,
			window: None,
			environment: Box::default(),
		});
	}

	fn detach(&self) {
		self.send(HostEvent::Detached {
			attachment: self.attachment,
		});
	}

	fn click(&self, tag: &str) {
		self.send(HostEvent::Click {
			attachment: self.attachment,
			seq: self.seq,
			node: self.tags[tag],
			source: ClickSource::Touch,
			x: 0.,
			y: 0.,
			modifiers: Modifiers::none(),
			click_count: 1,
		});
	}

	/// Applies the batches that come until the view has shown `text` since it attached.
	fn shows(&mut self, text: &str) {
		while !self.shown.iter().any(|shown| shown == text) {
			self.take_next();
		}
	}

	/// Takes the first request that `find` finds, from those that came and then from those that
	/// come, which batches come between.
	fn request(&mut self, find: impl Fn(&HostRequest) -> bool) -> HostRequest {
		loop {
			if let Some(at) = self.requests.iter().position(&find) {
				return self.requests.remove(at);
			}
			self.take_next();
		}
	}

	/// The id of the call or the stream that the app asked the host for as `name`.
	fn requested(&mut self, name: &str) -> RequestId {
		match self.request(|request| match request {
			HostRequest::Call { name: asked, .. } | HostRequest::OpenStream { name: asked, .. } => {
				*asked == name
			}
			_ => false,
		}) {
			HostRequest::Call { request, .. } | HostRequest::OpenStream { request, .. } => request,
			_ => unreachable!("the request found is a call or a stream"),
		}
	}

	/// What the app answered `call` with.
	fn answer(&mut self, call: AppCallId) -> Result<String, String> {
		match self.request(|request| match request {
			HostRequest::Reply { call: answered, .. }
			| HostRequest::Fail { call: answered, .. } => *answered == call,
			_ => false,
		}) {
			HostRequest::Reply { value, .. } => Ok(value),
			HostRequest::Fail { error, .. } => Err(error),
			_ => unreachable!("the request found answers a call"),
		}
	}

	/// Takes what the runtime gives the host next: a batch, which the view applies at once, or a
	/// request, which it keeps.
	fn take_next(&mut self) {
		let sent = self
			.sent
			.recv_timeout(Duration::from_secs(60))
			.expect("the runtime gives the host more");
		match sent {
			Sent::Batch(bytes) => self.apply(&bytes),
			Sent::Request(request) => self.requests.push(request),
			Sent::Keys => {}
			Sent::KeyAnswered { key, used } => self.key_answers.push((key, used)),
		}
	}

	fn apply(&mut self, bytes: &[u8]) {
		let batch = Batch::parse(bytes).expect("the guest writes well-formed batches");
		let header = batch.header();
		self.send(HostEvent::Applied {
			attachment: header.attachment,
			seq: header.seq,
		});
		if header.attachment != self.attachment {
			return;
		}
		self.seq = header.seq;
		for op in batch.ops() {
			let Op::SetProps { node, props } = op else {
				continue;
			};
			for change in props {
				match change {
					PropChange::Set(Prop::Text(text)) => self.shown.push(text.to_owned()),
					PropChange::Set(Prop::TestTag(tag)) if !tag.is_empty() => {
						self.tags.insert(tag.to_owned(), node);
					}
					_ => {}
				}
			}
		}
	}
}

impl Drop for App {
	fn drop(&mut self) {
		let (events, _) = android::event_queue();
		drop(mem::replace(&mut self.events, events));
		let runtime = self.runtime.take().expect("the runtime is joined once");
		if !thread::panicking() {
			runtime
				.join()
				.expect("the runtime ends without a panic once the host is gone");
		}
	}
}

#[test]
fn a_guest_renders_takes_clicks_wakes_for_its_timer_and_calls_its_host() {
	let mut app = App::start();
	let restored = app.requested(RestoredState::NAME);
	app.send(HostEvent::Reply {
		request: restored,
		value: "null".to_owned(),
	});
	app.attach();
	app.shows("Count: 0");

	let greet = app.requested("wasm.greet");
	app.send(HostEvent::Reply {
		request: greet,
		value: r#""Hello from the host""#.to_owned(),
	});
	app.shows("Greeting: Hello from the host");
	let ticks = app.requested("wasm.ticks");
	app.send(HostEvent::StreamItem {
		request: ticks,
		value: "1".to_owned(),
	});
	app.shows("Tick: 1");
	app.shows("Timer: fired");

	app.click("add-one");
	app.shows("Count: 1");
	let save = app.request(
		|request| matches!(request, HostRequest::Call { name, .. } if *name == SaveState::NAME),
	);
	let HostRequest::Call { arguments, .. } = save else {
		unreachable!("the request found is a call");
	};
	assert_eq!(arguments, r#"{"state":"1"}"#);
}

#[test]
fn a_new_module_keeps_the_state_that_the_app_kept_and_ends_what_the_old_one_asked() {
	let mut app = App::start();
	let restored = app.requested(RestoredState::NAME);
	app.send(HostEvent::Reply {
		request: restored,
		value: "null".to_owned(),
	});
	let old_ticks = app.requested("wasm.ticks");
	app.attach();
	app.shows("Count: 0");
	for count in ["Count: 1", "Count: 2"] {
		app.click("add-one");
		app.shows(count);
	}

	app.detach();
	let load = app.load(module());
	assert_eq!(app.answer(load), Ok("null".to_owned()));
	app.request(|request| *request == HostRequest::Cancel { request: old_ticks });
	let ticks = app.requested("wasm.ticks");
	assert!(
		ticks.0 > old_ticks.0,
		"the new app's requests have ids of their own"
	);
	app.attach();
	app.shows("Count: 2");
	assert!(
		!app.requests.iter().any(
			|request| matches!(request, HostRequest::Call { name, .. } if *name == RestoredState::NAME)
		),
		"the runtime restores the new app itself"
	);

	app.send(HostEvent::StreamItem {
		request: old_ticks,
		value: "7".to_owned(),
	});
	app.send(HostEvent::StreamItem {
		request: ticks,
		value: "8".to_owned(),
	});
	app.shows("Tick: 8");
	assert!(
		!app.shown.contains(&"Tick: 7".to_owned()),
		"what the old app's stream gives late reaches none"
	);
	app.click("add-one");
	app.shows("Count: 3");
}

#[test]
fn a_module_that_cannot_be_loaded_leaves_the_app_that_runs() {
	let mut app = App::start();
	app.attach();
	app.shows("Count: 0");

	let load = app.load(
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("Cargo.toml")
			.as_path(),
	);
	let error = app.answer(load).expect_err("a manifest is not a module");
	assert!(error.starts_with("the module is not a guest"), "{error}");
	app.click("add-one");
	app.shows("Count: 1");
}

#[test]
fn a_guest_adds_fonts_to_its_host_and_pastes_from_and_copies_to_its_clipboard() {
	let mut app = App::start();
	app.attach();
	app.shows("Fonts: added");
	assert_eq!(
		*app.device.fonts.lock().unwrap(),
		[b"fixture font".to_vec()]
	);

	*app.device.clipboard.lock().unwrap() = Some(ClipboardItem::new_string("from the host".into()));
	app.click("paste");
	app.shows("Pasted text/plain: from the host");
	let copied = app
		.device
		.clipboard
		.lock()
		.unwrap()
		.as_ref()
		.and_then(ClipboardItem::text);
	assert_eq!(copied.as_deref(), Some("sensitive Copied at 0"));
}

#[test]
fn a_guest_that_traps_leaves_no_app_until_a_new_module_restores_it() {
	let mut app = App::start();
	app.attach();
	app.shows("Count: 0");
	app.click("add-one");
	app.shows("Count: 1");

	app.click("panic");
	let call = app.call("wasm.count", "null".to_owned());
	assert_eq!(
		app.answer(call),
		Err("no module of the app runs".to_owned())
	);
	app.send(HostEvent::KeyDown {
		attachment: app.attachment,
		key: KeyId(1),
		event: KeyDownEvent {
			keystroke: Keystroke::default(),
			is_held: false,
		},
	});
	while app.key_answers.is_empty() {
		app.take_next();
	}
	assert_eq!(app.key_answers, [(KeyId(1), false)]);

	app.detach();
	let load = app.load(module());
	assert_eq!(app.answer(load), Ok("null".to_owned()));
	app.attach();
	app.shows("Count: 1");
}
