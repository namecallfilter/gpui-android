//! The host's half of the ABI: the loop that hands a guest its host's events and wakes it on time,
//! and hands the host what the guest asks of it, across the guests that replace each other.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

use gpui::android::{
	self, AppCallId, AppMethod, Connection, Host, HostEvent, HostMethod, HostRequest, KeyClaims,
	KeyId, Received, RequestId, RestoredState, SaveState,
};
use serde::Deserialize;
use wasmi::errors::LinkerError;
use wasmi::{Config, Error as Trap, Linker};

use crate::guest::{Asked, DefineImports, Guest, Imports, Loader};

/// Loads the module at `path`, an app built for `wasm32-unknown-unknown`, in place of the one that
/// runs, if any: the method that the Kotlin host calls with `GpuiHost.loadWasmModule`, which
/// [`run_with`] answers itself.
///
/// The host detaches every view from the app before it loads another module, and attaches them
/// again after, which renders them anew in the new module's app. That app is restored with the
/// state that the app before it last kept with [`SaveState`], if it kept one: [`RestoredState`]
/// returns that. Once the new module's entry point has run, the call returns, and the calls of the
/// app's methods that the app before it had not answered fail, as its requests are cancelled.
///
/// The call fails, and the app that runs goes on, if the module cannot be read, is not a guest, or
/// is the guest of another version of the ABI. It fails too if the module's entry point traps, and
/// the runtime then waits for the next module, as [`TrapPolicy::WaitForReload`] says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoadModule {
	pub path: PathBuf,
}

impl AppMethod for LoadModule {
	type Output = ();

	const NAME: &'static str = "gpui.wasm.load";
}

/// How [`run_with`] runs the app's modules. The default is what [`run`] runs them with.
#[derive(Default)]
pub struct RuntimeConfig {
	wasmi: Config,
	imports: Option<Box<DefineImports>>,
	on_trap: TrapPolicy,
}

impl RuntimeConfig {
	/// Configures the interpreter of each module with `config`, such as to limit how deep its calls
	/// go, in place of Wasmi's default configuration.
	#[must_use]
	pub fn wasmi(mut self, config: Config) -> Self {
		self.wasmi = config;
		self
	}

	/// Gives each module the imports that `define` defines in its linker, for a module of the app
	/// that imports more than the module `gpui_android` of the ABI, which the linker has already.
	/// A module whose imports `define` fails to define is not loaded.
	#[must_use]
	pub fn imports(
		mut self, define: impl Fn(&mut Linker<Imports>) -> Result<(), LinkerError> + 'static,
	) -> Self {
		self.imports = Some(Box::new(define));
		self
	}

	/// Does what `policy` says when a module traps.
	#[must_use]
	pub fn on_trap(mut self, policy: TrapPolicy) -> Self {
		self.on_trap = policy;
		self
	}
}

/// What [`run_with`] does when a module traps, as a module does when the app panics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrapPolicy {
	/// Logs the trap, and runs no module until the host loads the next: the requests of the one
	/// that trapped are cancelled, the calls of the app's methods that it had not answered fail, and
	/// so do those that the host calls until then. The views keep what they show.
	#[default]
	WaitForReload,
	/// Panics, which ends the process on Android, as a panic of an app built for Android does.
	Panic,
}

/// Runs the app of the modules that the host loads with [`LoadModule`], as [`run_with`] runs them
/// with the default [`RuntimeConfig`].
///
/// # Panics
///
/// Panics if no host is connected to the thread.
pub fn run() {
	run_with(RuntimeConfig::default());
}

/// Runs the app of the modules that the host loads with [`LoadModule`], on the thread that
/// [`android::connect`] connected the host to, until the host is gone: hands the module that runs
/// the host's events, as the host sends them but for the reports of a state that a later report of
/// it replaces, wakes it when its timers are due, and hands the host what it asks of it.
///
/// Until the host loads the first module, the calls of the app's methods fail, and the host's other
/// events are dropped.
///
/// # Panics
///
/// Panics if no host is connected to the thread, or if a module traps and `config` says to panic.
pub fn run_with(config: RuntimeConfig) {
	let Connection { host, mut queue } = android::take_connection()
		.expect("a host is connected to the thread that runs the app's modules");
	let RuntimeConfig {
		wasmi,
		imports,
		on_trap,
	} = config;
	let mut runtime = Runtime {
		loader: Loader::new(wasmi, imports, &*host),
		host,
		guest: None,
		on_trap,
		wake: None,
		requests: Requests::default(),
		calls: HashSet::new(),
		offered: HashSet::new(),
		kept: None,
		restored: None,
		answers: VecDeque::new(),
		names: HashSet::new(),
	};
	loop {
		match queue.recv_event(runtime.wake) {
			Received::Event(event) => runtime.handle(event),
			Received::TimedOut => runtime.run_guest(Guest::wake),
			Received::HostGone => return,
		}
	}
}

/// A guest, and what its host keeps of it and of the guests it replaced.
struct Runtime {
	host: Box<dyn Host>,
	loader: Loader,
	/// The guest that runs, or `None` before the first is loaded and after one traps.
	guest: Option<Guest>,
	on_trap: TrapPolicy,
	/// When the guest next wants waking, or `None` while it waits only for its host.
	wake: Option<Instant>,
	requests: Requests,
	/// The calls of the app's methods that the guest has not answered.
	calls: HashSet<AppCallId>,
	/// The keys that the guest was offered and has not answered for.
	offered: HashSet<KeyId>,
	/// The JSON of the state that a guest last kept with [`SaveState`], or `None` while none has
	/// kept one.
	kept: Option<String>,
	/// The JSON of the state that the guest is restored with, which the guest it replaced kept, or
	/// `None` if it replaced none that kept one. Android's own restored state is then its.
	restored: Option<String>,
	/// The answers to the guest's requests that the runtime gives itself, which the guest is handed
	/// once the export it asked in returns.
	answers: VecDeque<HostEvent>,
	/// The names of the methods and streams that guests asked for, kept for the life of the
	/// process: a [`HostRequest`] names them with a `&'static str`, as the names of an app built
	/// for Android are constants. An app has a few, which each guest asks for again.
	names: HashSet<&'static str>,
}

impl Runtime {
	fn handle(&mut self, event: HostEvent) {
		let event = match event {
			HostEvent::MethodCalled {
				call,
				ref name,
				ref arguments,
			} if name == LoadModule::NAME => return self.reload(call, arguments),
			HostEvent::MethodCalled { call, .. } if self.guest.is_none() => {
				let error = "no module of the app runs".to_owned();
				return self.host.request(HostRequest::Fail { call, error });
			}
			HostEvent::MethodCalled { call, .. } => {
				self.calls.insert(call);
				event
			}
			HostEvent::KeyDown { key, .. } if self.guest.is_none() => {
				return self.host.key_answered(key, false);
			}
			HostEvent::KeyDown { key, .. } => {
				self.offered.insert(key);
				event
			}
			HostEvent::CallCancelled { call } => {
				self.calls.remove(&call);
				event
			}
			HostEvent::Reply { request, value } => match self.requests.end(request) {
				Some(request) => HostEvent::Reply { request, value },
				None => return,
			},
			HostEvent::StreamItem { request, value } => match self.requests.guest_id(request) {
				Some(request) => HostEvent::StreamItem { request, value },
				None => return,
			},
			HostEvent::BytesReply { request, value } => match self.requests.end(request) {
				Some(request) => HostEvent::BytesReply { request, value },
				None => return,
			},
			HostEvent::BytesStreamItem { request, value } => {
				match self.requests.guest_id(request) {
					Some(request) => HostEvent::BytesStreamItem { request, value },
					None => return,
				}
			}
			HostEvent::StreamEnded { request } => match self.requests.end(request) {
				Some(request) => HostEvent::StreamEnded { request },
				None => return,
			},
			HostEvent::RequestFailed { request, error } => match self.requests.end(request) {
				Some(request) => HostEvent::RequestFailed { request, error },
				None => return,
			},
			event => event,
		};
		self.run_guest(|guest| guest.handle(&event));
	}

	/// Runs the guest, if one runs, with `run`, which calls one of its exports, and hands the host
	/// what the guest asked, and the guest the answers that the runtime gives itself.
	///
	/// # Panics
	///
	/// Panics if the guest traps and [`TrapPolicy::Panic`] says to.
	fn run_guest(&mut self, run: impl FnOnce(&mut Guest) -> Result<Option<Instant>, Trap>) {
		let Some(guest) = &mut self.guest else {
			return;
		};
		let mut ran = run(guest).map(|wake| (wake, guest.take_asked()));
		loop {
			let (wake, asked) = match ran {
				Ok(ran) => ran,
				Err(trap) => return self.trapped(&trap),
			};
			self.wake = wake;
			for asked in asked {
				self.hand_over(asked);
			}
			let (Some(answer), Some(guest)) = (self.answers.pop_front(), &mut self.guest) else {
				return;
			};
			ran = guest.handle(&answer).map(|wake| (wake, guest.take_asked()));
		}
	}

	/// Ends the guest that trapped with `trap`, as [`TrapPolicy`] says.
	fn trapped(&mut self, trap: &Trap) {
		match self.on_trap {
			TrapPolicy::Panic => panic!("the app's module trapped: {trap}"),
			TrapPolicy::WaitForReload => {
				log::error!(
					"the app's module trapped, and waits for the next to be loaded: {trap}"
				);
				self.guest = None;
				self.wake = None;
				self.answers.clear();
				self.end_requests("the app's module trapped before it answered");
			}
		}
	}

	/// Ends what the guest that no longer runs had asked of the host: cancels its requests, fails
	/// the calls that it had not answered with `error`, answers that it used none of the keys it was
	/// offered and had not answered for, and drops the keys that it claimed.
	fn end_requests(&mut self, error: &str) {
		for request in self.requests.forget() {
			self.host.request(HostRequest::Cancel { request });
		}
		for call in self.calls.drain() {
			self.host.request(HostRequest::Fail {
				call,
				error: error.to_owned(),
			});
		}
		for key in self.offered.drain() {
			self.host.key_answered(key, false);
		}
		self.host.claim_keys(KeyClaims::Only(Vec::new()));
	}

	/// Hands the host what the guest asked, under the host's ids for the guest's requests.
	fn hand_over(&mut self, asked: Asked) {
		let request = match asked {
			Asked::Submit(batch) => return self.host.submit(batch),
			Asked::Call {
				request,
				name,
				arguments,
			} => {
				if name == RestoredState::NAME
					&& let Some(state) = &self.restored
				{
					self.answers.push_back(HostEvent::Reply {
						request,
						value: state.clone(),
					});
					return;
				}
				if name == SaveState::NAME {
					self.kept = Some(kept_state(&arguments));
				}
				HostRequest::Call {
					request: self.requests.open(request),
					name: intern(&mut self.names, name),
					arguments,
				}
			}
			Asked::OpenStream {
				request,
				name,
				arguments,
			} => HostRequest::OpenStream {
				request: self.requests.open(request),
				name: intern(&mut self.names, name),
				arguments,
			},
			Asked::Cancel(request) => match self.requests.cancel(request) {
				Some(request) => HostRequest::Cancel { request },
				None => return,
			},
			Asked::Reply { call, value } => {
				self.calls.remove(&call);
				HostRequest::Reply { call, value }
			}
			Asked::Fail { call, error } => {
				self.calls.remove(&call);
				HostRequest::Fail { call, error }
			}
			Asked::ClaimKeys(claims) => return self.host.claim_keys(claims),
			Asked::KeyAnswered { key, used } => {
				self.offered.remove(&key);
				return self.host.key_answered(key, used);
			}
			Asked::TurnTook(took) => return self.host.turn_took(took),
		};
		self.host.request(request);
	}

	/// Replaces the guest with one of the module that `arguments` of a [`LoadModule`] call name, and
	/// answers the call.
	fn reload(&mut self, call: AppCallId, arguments: &str) {
		let load: LoadModule =
			serde_json::from_str(arguments).expect("the host names the module to load by its path");
		let guest = match self.loader.load(&load.path) {
			Ok(guest) => guest,
			Err(error) => {
				let error = error.to_string();
				log::error!("the app's module was not replaced: {error}");
				return self.host.request(HostRequest::Fail { call, error });
			}
		};
		self.end_requests("the app's module was replaced before it answered");
		self.restored.clone_from(&self.kept);
		self.guest = Some(guest);
		self.run_guest(Guest::start);
		self.host.request(match self.guest {
			Some(_) => loaded(call),
			None => HostRequest::Fail {
				call,
				error: "the app's module trapped as it started".to_owned(),
			},
		});
	}
}

/// The ids of the guest's open requests on the host's side. A guest numbers its requests from 1,
/// so the ids of a guest that replaced others are moved past theirs, and the answers to their
/// requests that come late answer none of its own.
#[derive(Debug, Default)]
struct Requests {
	/// How far past its own id the host's id of each of the guest's requests is.
	past: u64,
	/// The host's id of the last request that a guest opened.
	last: u64,
	/// The host's ids of the guest's open requests.
	open: HashSet<RequestId>,
}

impl Requests {
	/// Opens the guest's `request`, and returns the host's id of it.
	fn open(&mut self, request: RequestId) -> RequestId {
		let host = self.host_id(request);
		self.last = self.last.max(host.0);
		self.open.insert(host);
		host
	}

	/// The host's id of the guest's `request`.
	fn host_id(&self, request: RequestId) -> RequestId {
		RequestId(
			self.past
				.checked_add(request.0)
				.expect("guests make fewer than 2^64 requests"),
		)
	}

	/// The guest's id of the host's `request`, if it is one of the guest's open requests.
	fn guest_id(&self, request: RequestId) -> Option<RequestId> {
		self.open
			.contains(&request)
			.then(|| RequestId(request.0 - self.past))
	}

	/// Ends the host's `request`, which the host answered for the last time, and returns the
	/// guest's id of it, if it is one of the guest's open requests.
	fn end(&mut self, request: RequestId) -> Option<RequestId> {
		let guest = self.guest_id(request)?;
		self.open.remove(&request);
		Some(guest)
	}

	/// Ends the guest's `request`, which the guest cancelled, and returns the host's id of it, if it
	/// was open.
	fn cancel(&mut self, request: RequestId) -> Option<RequestId> {
		let host = self.host_id(request);
		self.open.remove(&host).then_some(host)
	}

	/// Ends every request of the guest, for a guest that replaces it, and returns the host's ids of
	/// those that were open.
	fn forget(&mut self) -> impl Iterator<Item = RequestId> {
		self.past = self.last;
		self.open.drain()
	}
}

/// The answer to the [`LoadModule`] `call`, once the module is loaded.
fn loaded(call: AppCallId) -> HostRequest {
	HostRequest::Reply {
		call,
		value: "null".to_owned(),
	}
}

/// The JSON of the state that a [`SaveState`] call with `arguments` keeps, which a
/// [`RestoredState`] call returns.
fn kept_state(arguments: &str) -> String {
	#[derive(Deserialize)]
	struct Kept {
		state: Option<String>,
	}
	let kept: Kept = serde_json::from_str(arguments).expect("the app's engine wrote the arguments");
	serde_json::to_string(&kept.state).expect("a string or null is JSON")
}

/// `name`, as it lives for the rest of the process, kept once in `names`.
fn intern(names: &mut HashSet<&'static str>, name: String) -> &'static str {
	if let Some(name) = names.get(name.as_str()) {
		return name;
	}
	let name: &'static str = Box::leak(name.into_boxed_str());
	names.insert(name);
	name
}
