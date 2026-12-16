//! Methods of the app that its own Android code calls, whether or not an Activity shows the app. A call
//! is answered through the host as the app's own requests go out, so it is answered after the requests
//! that its method made.

use std::rc::Rc;

use anyhow::{Context as _, anyhow};
use gpui_util::collections::FxHashMap;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{App, Task};

/// A method of the app that its Android code calls, whose value is the arguments of one call.
///
/// The app registers the method with
/// [`AppExt::register_method`](crate::native::AppExt::register_method), and the Android code calls it
/// with `GpuiHost.callApp`. The arguments are a struct with named fields or a map, which the Android code
/// gives as a `JSONObject`, or a unit struct, for which it gives none.
///
/// # Examples
///
/// ```
/// use gpui::App;
/// use gpui::native::{AppExt, AppMethod};
/// use gpui::prelude::*;
/// use serde::Deserialize;
///
/// /// Fetches what is new on the server, and returns how much that is.
/// #[derive(Deserialize)]
/// struct Sync {
/// 	account: String,
/// }
///
/// impl AppMethod for Sync {
/// 	type Output = usize;
///
/// 	const NAME: &'static str = "com.example.sync";
/// }
///
/// async fn fetch(account: String) -> anyhow::Result<Vec<String>> {
/// 	Ok(vec![format!("a message for {account}")])
/// }
///
/// fn register(cx: &mut App) {
/// 	cx.register_method(|sync: Sync, cx| {
/// 		cx.background_spawn(async move { Ok(fetch(sync.account).await?.len()) })
/// 	});
/// }
/// ```
pub trait AppMethod: DeserializeOwned + 'static {
	/// What the method returns, which the Android code is given as JSON.
	type Output: Serialize + 'static;

	/// The name that the Android code calls the method by. All the methods of an app share one set of
	/// names, which is not that of the [`HostMethod`](crate::native::HostMethod)s.
	const NAME: &'static str;
}

/// A call of one of the app's methods. No two that the host tells an app of have the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AppCallId(pub u64);

/// Starts a method with JSON arguments, and returns the task that runs it and then answers the call.
type Start = dyn Fn(AppCallId, &str, &mut App) -> Task<()>;

/// The methods that the app has registered, and the calls of them that it has not answered.
#[derive(Default)]
pub(crate) struct AppMethods {
	registered: FxHashMap<&'static str, Rc<Start>>,
	running: FxHashMap<AppCallId, Task<()>>,
}

impl AppMethods {
	pub(super) fn register<M: AppMethod>(
		&mut self, method: impl Fn(M, &mut App) -> Task<anyhow::Result<M::Output>> + 'static,
	) {
		let start = move |call, arguments: &str, cx: &mut App| {
			let output = serde_json::from_str(arguments)
				.context("the arguments are of another type")
				.map(|arguments| method(arguments, cx));
			cx.spawn(async move |cx| {
				let value = match output {
					Ok(output) => output.await,
					Err(error) => Err(error),
				};
				let value = value.and_then(|value| {
					serde_json::to_string(&value).context("what the method returned has no JSON")
				});
				// With the app gone there is nobody left to answer for.
				let _: anyhow::Result<()> = cx.update(|cx| {
					cx.methods.running.remove(&call);
					cx.host_requests.answer(call, value);
				});
			})
		};
		self.registered.insert(M::NAME, Rc::new(start));
	}

	/// Drops what answers `call`, unless it is answered already.
	pub(super) fn cancel(&mut self, call: AppCallId) {
		self.running.remove(&call);
	}
}

/// Starts the method that `cx` has registered as `name` with `arguments`, which are JSON, to answer `call`.
pub(super) fn start(cx: &mut App, call: AppCallId, name: &str, arguments: &str) {
	// The method is given the app, and can register another in its place.
	let Some(start) = cx.methods.registered.get(name).map(Rc::clone) else {
		let error = anyhow!("the app has registered no method as `{name}`");
		cx.host_requests.answer(call, Err(error));
		return;
	};
	let running = start(call, arguments, cx);
	cx.methods.running.insert(call, running);
}
