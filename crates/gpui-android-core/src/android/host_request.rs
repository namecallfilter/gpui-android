//! Calls of the app's own Android code, and streams of what it tells the app. A request outlives the
//! Activity that shows the app: it names no attachment, and ends when the Android code answers it or
//! the app drops it.

use std::cell::RefCell;
use std::fmt::{self, Debug, Formatter};
use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, ready};
use std::{future, mem};

use futures_channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures_core::Stream;
use gpui_util::collections::FxHashMap;
use serde::de::value::SeqDeserializer;
use serde::de::{self, DeserializeOwned, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::android::AppCallId;

/// A method of the app's Android code, whose value is the arguments of one call.
///
/// The Android code registers the method with `GpuiHost.registerMethod`, and
/// [`AppExt::call_host`](crate::android::AppExt::call_host) calls it. The arguments are a struct with
/// named fields or a map, which the method is given as a `JSONObject`, or a unit struct, which it is
/// given as an empty one.
///
/// # Examples
///
/// ```
/// use gpui::android::{AppExt, HostMethod};
/// use gpui::{App, TaskExt as _};
/// use serde::{Deserialize, Serialize};
///
/// /// Asks the user a question, and returns whether they said yes.
/// #[derive(Serialize)]
/// struct Confirm<'a> {
/// 	question: &'a str,
/// }
///
/// impl HostMethod for Confirm<'_> {
/// 	type Output = bool;
///
/// 	const NAME: &'static str = "com.example.confirm";
/// }
///
/// fn delete(cx: &App) {
/// 	let confirmed = cx.call_host(&Confirm {
/// 		question: "Delete it?",
/// 	});
/// 	cx.spawn(async move |cx| {
/// 		if confirmed.await? {
/// 			cx.update(|_cx| { /* Delete it. */ });
/// 		}
/// 		anyhow::Ok(())
/// 	})
/// 	.detach_and_log_err(cx);
/// }
/// ```
pub trait HostMethod: Serialize {
	/// What the method returns, read from the JSON of what the Android code returned, or the
	/// [`HostBytes`] of a `ByteArray` that it returned.
	type Output: DeserializeOwned;

	/// The name that the Android code registers the method as. All the methods of an app share one
	/// set of names, so a library puts a name of its own in front of them, as the host puts `gpui.` in
	/// front of those it registers itself.
	const NAME: &'static str;
}

/// A stream of values from the app's Android code, whose value is the arguments it is opened with.
///
/// The Android code registers the stream with `GpuiHost.registerStream`, and
/// [`AppExt::open_host_stream`](crate::android::AppExt::open_host_stream) opens it. The arguments are
/// as a [`HostMethod`]'s are.
pub trait HostStream: Serialize {
	/// What the stream gives, each read from the JSON of a value that the Android code emitted, or
	/// the [`HostBytes`] of a `ByteArray` that it emitted.
	type Item: DeserializeOwned;

	/// The name that the Android code registers the stream as, in a set of names that the app's
	/// streams share and its methods do not.
	const NAME: &'static str;
}

/// Why a [`HostCall`] or a [`HostItems`] has no value to give.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum HostError {
	/// The Android code has registered no method, or no stream, as this name.
	#[error("the app's Android code has registered nothing as `{0}` with `GpuiHost`")]
	NotRegistered(String),
	/// The Android code needs an Activity, and none shows the app, or the one it used was destroyed,
	/// as Android does when it makes the Activity again for a new configuration.
	#[error("no Activity shows the app, or the one in use was destroyed")]
	NoActivity,
	/// The Android code threw this exception.
	#[error("the app's Android code failed: {0}")]
	Failed(String),
	/// The Android code threw a `HostCallException`, which gives why it failed as `code`, a reason
	/// that the app can match, and `message`, with `details`, the JSON of a `JSONObject` that tells
	/// more, if it gave one.
	#[error("the app's Android code failed with `{code}`: {message}")]
	Coded {
		code: String,
		message: String,
		details: Option<String>,
	},
	/// The arguments have no JSON, for this reason. The Android code was not asked.
	#[error("the arguments have no JSON: {0}")]
	Arguments(String),
	/// What the Android code gave is not of the type that the [`HostMethod`] or the [`HostStream`]
	/// says, for this reason.
	#[error("what the app's Android code gave is of another type: {0}")]
	Value(String),
}

/// The bytes of a `ByteArray` that the Android code returned or emitted, which cross as they are
/// rather than as JSON. A [`HostMethod::Output`] or a [`HostStream::Item`] of this type takes them,
/// as does an `Option` of it or a newtype around it, and so does a `Vec<u8>`. Bytes that reach any
/// other type, and JSON that reaches this one, fail with [`HostError::Value`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct HostBytes(pub Vec<u8>);

impl<'de> Deserialize<'de> for HostBytes {
	fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		struct Bytes;

		impl Visitor<'_> for Bytes {
			type Value = HostBytes;

			fn expecting(&self, f: &mut Formatter<'_>) -> fmt::Result {
				f.write_str("the bytes of a `ByteArray`")
			}

			fn visit_byte_buf<E: de::Error>(self, bytes: Vec<u8>) -> Result<HostBytes, E> {
				Ok(HostBytes(bytes))
			}
		}

		deserializer.deserialize_byte_buf(Bytes)
	}
}

/// What the Android code gave a request: the JSON of a value, or the bytes of a `ByteArray`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HostValue {
	Json(String),
	Bytes(Vec<u8>),
}

impl HostValue {
	fn read<T: DeserializeOwned>(self) -> Result<T, HostError> {
		match self {
			Self::Json(json) => serde_json::from_str(&json),
			Self::Bytes(bytes) => T::deserialize(OwnedBytes(bytes)),
		}
		.map_err(|error| HostError::Value(error.to_string()))
	}
}

/// Hands the visitor the bytes themselves, which a type that takes bytes, such as [`HostBytes`],
/// accepts, or one by one to a type that asks for a sequence, such as `Vec<u8>`, which read a
/// `ByteArray` as a JSON array before it crossed as bytes.
struct OwnedBytes(Vec<u8>);

impl<'de> Deserializer<'de> for OwnedBytes {
	type Error = serde_json::Error;

	serde::forward_to_deserialize_any! {
		bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
		unit_struct tuple tuple_struct map struct enum identifier ignored_any
	}

	fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
		visitor.visit_byte_buf(self.0)
	}

	fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
		visitor.visit_some(self)
	}

	fn deserialize_newtype_struct<V: Visitor<'de>>(
		self, _name: &'static str, visitor: V,
	) -> Result<V::Value, Self::Error> {
		visitor.visit_newtype_struct(self)
	}

	fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
		SeqDeserializer::new(self.0.into_iter()).deserialize_any(visitor)
	}
}

/// A call of a [`HostMethod`], which returns what the method returned. Dropping it cancels the call.
///
/// It stays on the app's thread. A future of the background executor can wait for the
/// [`Task`](crate::Task) of a foreground future that waits for it.
#[derive(Debug)]
#[must_use = "dropping a call cancels it"]
pub struct HostCall<T>(HostItems<T>);

impl<T: DeserializeOwned> Future for HostCall<T> {
	type Output = Result<T, HostError>;

	/// # Panics
	///
	/// Panics if the call is polled again after it returned.
	fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
		let reply = ready!(Pin::new(&mut self.0).poll_next(cx));
		Poll::Ready(reply.expect("a call is answered once, and not polled after it returned"))
	}
}

/// What a [`HostStream`] gives, in the order the Android code emitted it and with none skipped.
/// Dropping it closes the stream.
///
/// A stream that fails gives the error and ends. An item that is not of the stream's type is a
/// [`HostError::Value`], which the next item follows.
#[must_use = "dropping the items closes their stream"]
pub struct HostItems<T> {
	request: RequestId,
	requests: HostRequests,
	replies: UnboundedReceiver<Result<HostValue, HostError>>,
	item: PhantomData<fn() -> T>,
}

impl<T> HostItems<T> {
	/// Puts the request that `request` makes of its id and of the JSON of `arguments` on `requests`.
	fn request(
		requests: &HostRequests, arguments: &impl Serialize,
		request: impl FnOnce(RequestId, String) -> HostRequest,
	) -> Self {
		let (sender, replies) = mpsc::unbounded();
		let arguments = serde_json::to_string(arguments);
		let mut state = requests.0.borrow_mut();
		state.last += 1;
		let id = RequestId(state.last);
		match arguments {
			Ok(arguments) => {
				state.open.insert(id, sender);
				state.unsent.push(request(id, arguments));
			}
			Err(error) => sender
				.unbounded_send(Err(HostError::Arguments(error.to_string())))
				.expect("the receiver is not dropped yet"),
		}
		Self {
			request: id,
			requests: requests.clone(),
			replies,
			item: PhantomData,
		}
	}
}

impl<T: DeserializeOwned> HostItems<T> {
	/// Waits for the next item, or returns `None` once the stream has ended.
	pub async fn next(&mut self) -> Option<Result<T, HostError>> {
		future::poll_fn(|cx| Pin::new(&mut *self).poll_next(cx)).await
	}
}

impl<T: DeserializeOwned> Stream for HostItems<T> {
	type Item = Result<T, HostError>;

	fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
		let reply = ready!(Pin::new(&mut self.replies).poll_next(cx));
		Poll::Ready(reply.map(|reply| reply?.read()))
	}
}

impl<T> Drop for HostItems<T> {
	fn drop(&mut self) {
		self.requests.cancel(self.request);
	}
}

impl<T> Debug for HostItems<T> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("HostItems")
			.field("request", &self.request)
			.finish_non_exhaustive()
	}
}

/// A call or an open stream of the app's Android code. No two that an app makes have the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

/// What the app asks of its Android code through its [`Host`](crate::android::Host), and how it answers the
/// calls that the Android code makes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRequest {
	/// Call the method registered as `name` with `arguments`, which are JSON, and answer with a
	/// [`HostEvent::Reply`](crate::android::HostEvent::Reply) or a
	/// [`HostEvent::RequestFailed`](crate::android::HostEvent::RequestFailed).
	Call {
		request: RequestId,
		name: &'static str,
		arguments: String,
	},
	/// Open the stream registered as `name` with `arguments`, which are JSON, and tell of each item
	/// with a [`HostEvent::StreamItem`](crate::android::HostEvent::StreamItem) until it ends with a
	/// [`HostEvent::StreamEnded`](crate::android::HostEvent::StreamEnded) or a
	/// [`HostEvent::RequestFailed`](crate::android::HostEvent::RequestFailed).
	OpenStream {
		request: RequestId,
		name: &'static str,
		arguments: String,
	},
	/// Stop what `request` asked for, as the app has dropped it and reads no more of what it gives.
	/// The host may have answered it already.
	Cancel { request: RequestId },
	/// Return `value`, which is JSON, from `call`, unless the Android code has given the call up.
	Reply { call: AppCallId, value: String },
	/// Fail `call` for the reason `error`, unless the Android code has given the call up.
	Fail { call: AppCallId, error: String },
}

/// The calls and streams that the app has open, shared with each of them so that dropping one
/// cancels it.
#[derive(Debug, Clone, Default)]
pub(crate) struct HostRequests(Rc<RefCell<State>>);

#[derive(Debug, Default)]
struct State {
	/// The id of the last request, or 0 before the first.
	last: u64,
	/// Where the answers of each request go that the host has not ended and the app not dropped.
	open: FxHashMap<RequestId, UnboundedSender<Result<HostValue, HostError>>>,
	/// What the host is to be given when the turn ends.
	unsent: Vec<HostRequest>,
}

impl HostRequests {
	pub(super) fn call<M: HostMethod>(&self, method: &M) -> HostCall<M::Output> {
		HostCall(HostItems::request(self, method, |request, arguments| {
			HostRequest::Call {
				request,
				name: M::NAME,
				arguments,
			}
		}))
	}

	pub(super) fn open_stream<S: HostStream>(&self, stream: &S) -> HostItems<S::Item> {
		HostItems::request(self, stream, |request, arguments| HostRequest::OpenStream {
			request,
			name: S::NAME,
			arguments,
		})
	}

	/// Answers `call`, a call of one of the app's methods, with the JSON of what it returned or why it
	/// failed.
	pub(super) fn answer(&self, call: AppCallId, value: anyhow::Result<String>) {
		self.0.borrow_mut().unsent.push(match value {
			Ok(value) => HostRequest::Reply { call, value },
			Err(error) => HostRequest::Fail {
				call,
				error: format!("{error:#}"),
			},
		});
	}

	/// What the host has not been given yet, oldest first.
	pub(crate) fn take_unsent(&self) -> Vec<HostRequest> {
		mem::take(&mut self.0.borrow_mut().unsent)
	}

	/// Gives the stream `request` its next item, unless the app has dropped it.
	pub(crate) fn item(&self, request: RequestId, item: HostValue) {
		if let Some(replies) = self.0.borrow().open.get(&request) {
			send(replies, Ok(item));
		}
	}

	/// Ends `request`, after what it returned or why it failed if `reply` is either, unless the app
	/// has dropped it.
	pub(crate) fn end(&self, request: RequestId, reply: Option<Result<HostValue, HostError>>) {
		let replies = self.0.borrow_mut().open.remove(&request);
		if let Some((replies, reply)) = replies.zip(reply) {
			send(&replies, reply);
		}
	}

	fn cancel(&self, request: RequestId) {
		let mut state = self.0.borrow_mut();
		if state.open.remove(&request).is_some() {
			state.unsent.push(HostRequest::Cancel { request });
		}
	}
}

fn send(
	replies: &UnboundedSender<Result<HostValue, HostError>>, reply: Result<HostValue, HostError>,
) {
	replies
		.unbounded_send(reply)
		.expect("a request that is dropped is not open, and only dropping it closes its channel");
}
