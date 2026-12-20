use std::fs::File;
use std::io;
use std::sync::Arc;

use crate::android::media_session::{MediaAction, MediaActions, MediaSession, SetMediaSession};
use crate::android::picture_in_picture::{
	EnterPictureInPicture, PictureInPicture, PictureInPictureChanges, SetPictureInPictureOnLeave,
};
use crate::android::selection::Selection;
use crate::android::system_method::{
	HapticFeedback, OpenCustomTab, PerformHapticFeedback, PrefetchImage, ShowToast, ToastDuration,
};
use crate::android::window_controls::{ScreenOrientation, SetKeepScreenOn, SetScreenOrientation};
use crate::android::{
	AppMethod, ContentMode, HostCall, HostItems, HostMethod, HostStream, ViewRender,
};
use crate::element::seal::Sealed;
use crate::image_location::ImageLocation;
use crate::{App, ClipboardItem, Entity, ImageSource, Subscription, Task, TaskExt as _};

// Android's clips of these types have text in their items, and one of `text/uri-list` a URI and no text.
const CLIPBOARD_TEXT_TYPES: [&str; 2] = ["text/plain", "text/html"];

/// What this engine adds to [`App`]: calls to and from its own Android code, Custom Tabs, haptic feedback,
/// toasts, images that are loaded ahead, the clipboard's sensitive text and what it holds, whether the
/// screen stays on and which way up it is, picture-in-picture, the media session, the files behind
/// `content` URIs, which views the window rendered and why, and observers of a part of an entity.
pub trait AppExt: Sealed {
	/// Calls `method` on Android's main thread, once the turn that this is called in ends. The
	/// methods that an app calls are started in the order it called them.
	///
	/// The call goes on while no Activity shows the app and while one is made in place of
	/// another, unless the method itself needs the Activity. Dropping what this returns cancels the
	/// call.
	fn call_host<M: HostMethod>(&self, method: &M) -> HostCall<M::Output>;

	/// Opens `stream` on Android's main thread, once the turn that this is called in ends.
	///
	/// It stays open as a call goes on, and is closed by dropping what this returns.
	fn open_host_stream<S: HostStream>(&self, stream: &S) -> HostItems<S::Item>;

	/// Registers `method` as what the app's Android code calls with `GpuiHost.callApp` for an
	/// [`AppMethod`] of this name, in place of any registered as it before. `method` runs on the app's
	/// thread, and the call returns what its task returns, or fails with the error.
	///
	/// The app registers its methods in the function it gives
	/// [`Application::run`](crate::Application::run), as a call can be what starts the app, and fails if
	/// nothing is registered by the time that function returns. The app then has no Activity: the
	/// function runs as it always does, and the window is rendered once an Activity shows the app.
	///
	/// A call goes on across Activities, and the app's process for as long as the Android code waits for
	/// it. If the Android code gives the call up, as when Android stops a worker, the task is dropped.
	fn register_method<M: AppMethod>(
		&mut self, method: impl Fn(M, &mut App) -> Task<anyhow::Result<M::Output>> + 'static,
	);

	/// Opens the web page at `url` in a Custom Tab of the user's browser, which is shown over the
	/// Activity that shows the app and goes back to it. A browser that has no Custom Tabs opens the
	/// page as [`App::open_url`] has it do, and a page that does not open is logged.
	#[track_caller]
	fn open_custom_tab(&self, url: &str);

	/// Has the device give `feedback`, once the turn that this is called in ends.
	///
	/// A device that has no vibrator and one whose user has turned touch feedback off give none.
	#[track_caller]
	fn perform_haptic_feedback(&self, feedback: HapticFeedback);

	/// Shows `text` in a toast of Android's for `duration`, after the toasts that are shown or waiting.
	///
	/// It needs no Activity, but Android drops the toast of an app in the background that may not post
	/// notifications.
	#[track_caller]
	fn show_toast(&self, text: &str, duration: ToastDuration);

	/// Has the host load the image at `source` and keep it, for an element that shows it later, once
	/// the turn that this is called in ends. An image that cannot be loaded is logged, and loaded
	/// again for an element that shows it.
	///
	/// The image is kept in memory and, if it comes from the network, on disk, until there are too
	/// many that were used since. An [`img`](crate::img) shows one that is in memory at once. An
	/// animated image is kept on disk only, and nothing is loaded for an image that the app has in
	/// memory itself.
	#[track_caller]
	fn prefetch_image(&self, source: impl Into<ImageSource>);

	/// Keeps the screen on while an Activity that shows the app is in sight, if `keep_on`, or lets
	/// it turn off as the user's settings have it. It holds until the app sets it again, in each
	/// Activity that shows the app.
	#[track_caller]
	fn set_keep_screen_on(&self, keep_on: bool);

	/// Locks the screen to `orientation` while an Activity that shows the app is in front, or
	/// unlocks it with `None`, which leaves it as the `android:screenOrientation` of the Activity's
	/// manifest entry has it. It holds until the app sets it again, in each Activity that shows
	/// the app.
	///
	/// Android ignores it in split screen and, from Android 16 on for an app that targets that
	/// version or later, on a screen at least 600 dp across. The window's
	/// [`viewport_size`](crate::Window::viewport_size) says which way up it is.
	#[track_caller]
	fn set_screen_orientation(&self, orientation: Option<ScreenOrientation>);

	/// Shows the app in picture-in-picture, in a small window over the other apps, as `picture`
	/// says: an aspect ratio alone, or a [`PictureInPicture`] with where the video is in the window.
	///
	/// The call returns whether Android took the app there. It does not on a device that has no
	/// picture-in-picture, as some with little memory have none, and for a user who turned it off for
	/// the app. The call fails if the Activity is not in front or its manifest entry does not set
	/// `android:supportsPictureInPicture="true"`.
	fn enter_picture_in_picture(&self, picture: impl Into<PictureInPicture>) -> HostCall<bool>;

	/// Has Android show the app in picture-in-picture, as
	/// [`enter_picture_in_picture`](Self::enter_picture_in_picture) does, when the user leaves it for the
	/// home screen or another app, or lets them leave it with `None`. It holds until the app sets it
	/// again, in each Activity that shows the app.
	///
	/// An app sets it while it plays a video, and not while the video is paused.
	#[track_caller]
	fn set_picture_in_picture_on_leave(&self, picture: Option<PictureInPicture>);

	/// Opens a stream of whether the app is shown in picture-in-picture: first whether it is now, and
	/// then each change.
	///
	/// There is room for the video alone there, and the user's touches do not reach the app. A change
	/// to `false` is the user's going back to the app or closing the window, after which the Activity
	/// is not resumed.
	fn picture_in_picture_changes(&self) -> HostItems<bool>;

	/// Tells Android what the app plays, with `None` for nothing. Android shows it, and gives the app
	/// what the user asks of it in [`media_actions`](Self::media_actions), with the buttons of the
	/// picture-in-picture window, those of a headset and other devices that control media.
	///
	/// The app tells of it again at each change of what `session` says.
	#[track_caller]
	fn set_media_session(&self, session: Option<&MediaSession>);

	/// Opens a stream of what the user asks of the media that the app plays, from now on. The app does
	/// it, and tells of the change with [`set_media_session`](Self::set_media_session).
	fn media_actions(&self) -> HostItems<MediaAction>;

	/// Opens the file at the `content` URI `uri` for reading, on a thread of the background executor,
	/// as the file may take a while to come: the app that has it may fetch it first. The file's bytes
	/// go from that app to this one's [`File`] alone.
	///
	/// Such a URI comes from [`PickFiles`](crate::android::PickFiles) or another app. The app can read it
	/// until the Activity that was given it finishes, or for good once it keeps its access with
	/// [`KeepContentAccess`](crate::android::KeepContentAccess).
	/// [`QueryContent`](crate::android::QueryContent) says what the file is.
	///
	/// The task fails with an error of [`ErrorKind::NotFound`](io::ErrorKind::NotFound) if there is no
	/// such file, and of [`ErrorKind::PermissionDenied`](io::ErrorKind::PermissionDenied) if the app may
	/// not read it. A host that opens no such URIs fails with
	/// [`ErrorKind::Unsupported`](io::ErrorKind::Unsupported).
	///
	/// # Examples
	///
	/// ```
	/// use std::io::Read as _;
	///
	/// use gpui::App;
	/// use gpui::android::AppExt;
	/// use gpui::prelude::*;
	///
	/// fn count_lines(uri: &str, cx: &App) {
	/// 	let file = cx.open_content(uri);
	/// 	cx.background_spawn(async move {
	/// 		let mut text = String::new();
	/// 		file.await?.read_to_string(&mut text)?;
	/// 		Ok::<_, std::io::Error>(text.lines().count())
	/// 	})
	/// 	.detach();
	/// }
	/// ```
	fn open_content(&self, uri: &str) -> Task<io::Result<File>> {
		self.open_content_with_mode(uri, ContentMode::Read)
	}

	/// Opens the file at the `content` URI `uri` for `mode`, as
	/// [`open_content`](Self::open_content) opens it for reading.
	///
	/// The app can write a file that the system's document picker returned if the file's provider lets
	/// it, and keeps its access to write with [`KeepContentAccess`](crate::android::KeepContentAccess)
	/// of [`ContentMode::Write`]. The task fails with an error of
	/// [`ErrorKind::PermissionDenied`](io::ErrorKind::PermissionDenied) if the app may not open the file
	/// for `mode`.
	fn open_content_with_mode(&self, uri: &str, mode: ContentMode) -> Task<io::Result<File>>;

	/// Puts `item` on the clipboard as [`App::write_to_clipboard`] does, marked as sensitive, as a
	/// password is: from Android 13 on, the system does not show it in its preview of what was
	/// copied, and keyboards that read the mark do not suggest it.
	fn write_sensitive_to_clipboard(&self, item: ClipboardItem);

	/// Returns whether there is text on the clipboard, which [`App::read_from_clipboard`] would read,
	/// without reading it: from Android 12 on, Android tells the user each time that the app reads the
	/// clipboard, but not that it asks this, as for whether to show a Paste button. It is `false`
	/// while the app's window has no input focus.
	#[must_use]
	fn has_clipboard_text(&self) -> bool;

	/// Returns the MIME types of what is on the clipboard, such as `text/plain`, without reading it,
	/// as [`has_clipboard_text`](Self::has_clipboard_text) does, or none if there is nothing or the
	/// app's window has no input focus.
	#[must_use]
	fn clipboard_mime_types(&self) -> Vec<String>;

	/// The views that the last render of a window rendered, in the order it rendered them, each with
	/// why. It is empty until a window is first rendered, and a turn that renders nothing leaves it
	/// as it was.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::App;
	/// use gpui::android::{AppExt, RenderCause};
	///
	/// /// The types of the views that the last render rendered because something notified them.
	/// fn notified_views(cx: &App) -> Vec<&'static str> {
	/// 	let renders = cx.last_renders().iter();
	/// 	let notified = renders.filter(|render| matches!(render.cause, RenderCause::Notified(_)));
	/// 	notified.map(|render| render.view_type).collect()
	/// }
	/// ```
	fn last_renders(&self) -> &[ViewRender];

	/// Logs each view as a render renders it, and why, from the next render on, if `log`, or stops
	/// if not. Each is logged at the info level with the target `gpui::render`, which on Android is
	/// a line of logcat with the tag `gpui`.
	fn log_renders(&mut self, log: bool);

	/// Has each node that a render makes or changes from now on tell the host the type of the view
	/// that rendered it and its element's id, if `name`, or tell it nothing if not. The host shows
	/// them in Android Studio's Layout Inspector, as the `gpuiName` of the node's view. A debug
	/// build names its nodes until the app says otherwise, and a release build and a `TestApp` do
	/// not.
	fn name_nodes(&mut self, name: bool);

	/// Observe the part of `entity` that `select` takes from it: at each notify of `entity`, as
	/// [`App::observe`] is, `on_change` is called with the part if it differs from what `select`
	/// took the time before. Returns a subscription and persists until the subscription is
	/// dropped.
	///
	/// The part is first taken now, so `on_change` is not called for it. The notifies of a turn are
	/// told of once, after it, so a turn that changes the part and changes it back calls nothing.
	///
	/// A render tracks the entities it reads: a view whose `render` calls `entity.read(cx)` is
	/// rendered again at each notify of `entity`, whatever `select` takes. A view that is to be
	/// rendered only for the part keeps the part in its own state, is notified of it from
	/// `on_change`, and does not read `entity` in `render`, as in the example of
	/// [`ContextExt::observe_selected`](super::ContextExt::observe_selected).
	///
	/// # Panics
	///
	/// Panics if `entity` is being updated.
	fn observe_selected<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, select: impl Fn(&W, &App) -> S + 'static,
		on_change: impl FnMut(Entity<W>, &S, &mut App) + 'static,
	) -> Subscription;
}

impl Sealed for App {}

impl AppExt for App {
	fn call_host<M: HostMethod>(&self, method: &M) -> HostCall<M::Output> {
		self.host_requests.call(method)
	}

	fn open_host_stream<S: HostStream>(&self, stream: &S) -> HostItems<S::Item> {
		self.host_requests.open_stream(stream)
	}

	fn register_method<M: AppMethod>(
		&mut self, method: impl Fn(M, &mut App) -> Task<anyhow::Result<M::Output>> + 'static,
	) {
		self.methods.register(method);
	}

	fn open_custom_tab(&self, url: &str) {
		self.tell_host(&OpenCustomTab { url });
	}

	fn perform_haptic_feedback(&self, feedback: HapticFeedback) {
		self.tell_host(&PerformHapticFeedback {
			feedback: feedback as i32,
		});
	}

	fn show_toast(&self, text: &str, duration: ToastDuration) {
		self.tell_host(&ShowToast {
			text,
			duration: duration as i32,
		});
	}

	fn prefetch_image(&self, source: impl Into<ImageSource>) {
		if let ImageLocation::Uri(uri) = source.into().location()
			&& !uri.is_empty()
		{
			self.tell_host(&PrefetchImage { uri: &uri });
		}
	}

	fn set_keep_screen_on(&self, keep_on: bool) {
		self.tell_host(&SetKeepScreenOn { keep_on });
	}

	fn set_screen_orientation(&self, orientation: Option<ScreenOrientation>) {
		self.tell_host(&SetScreenOrientation { orientation });
	}

	fn enter_picture_in_picture(&self, picture: impl Into<PictureInPicture>) -> HostCall<bool> {
		self.call_host(&EnterPictureInPicture {
			picture: picture.into(),
		})
	}

	fn set_picture_in_picture_on_leave(&self, picture: Option<PictureInPicture>) {
		self.tell_host(&SetPictureInPictureOnLeave { picture });
	}

	fn picture_in_picture_changes(&self) -> HostItems<bool> {
		self.open_host_stream(&PictureInPictureChanges)
	}

	fn set_media_session(&self, session: Option<&MediaSession>) {
		let artwork = session
			.and_then(|session| session.artwork.as_ref())
			.map(ImageSource::location)
			.filter(|artwork| !artwork.uri().is_empty());
		let call = self.call_host(&SetMediaSession {
			session,
			artwork: artwork.as_ref().map(|artwork| artwork.uri().as_ref()),
		});
		// The host loads the artwork before it returns, and reads an image in memory only while
		// the app holds it.
		self.foreground_executor()
			.spawn(async move {
				let told = call.await;
				drop(artwork);
				told
			})
			.detach_and_log_err(self);
	}

	fn media_actions(&self) -> HostItems<MediaAction> {
		self.open_host_stream(&MediaActions)
	}

	fn open_content_with_mode(&self, uri: &str, mode: ContentMode) -> Task<io::Result<File>> {
		let files = Arc::clone(&self.content_files);
		let uri = uri.to_owned();
		self.background_executor()
			.spawn(async move { files.open(&uri, mode) })
	}

	fn write_sensitive_to_clipboard(&self, item: ClipboardItem) {
		self.clipboard.write_sensitive(item);
	}

	fn has_clipboard_text(&self) -> bool {
		self.clipboard
			.mime_types()
			.iter()
			.any(|mime_type| CLIPBOARD_TEXT_TYPES.contains(&mime_type.as_str()))
	}

	fn clipboard_mime_types(&self) -> Vec<String> {
		self.clipboard.mime_types()
	}

	fn last_renders(&self) -> &[ViewRender] {
		&self.renders
	}

	fn log_renders(&mut self, log: bool) {
		self.debugging.log_renders = log;
	}

	fn name_nodes(&mut self, name: bool) {
		self.debugging.name_nodes = name;
	}

	fn observe_selected<W: 'static, S: PartialEq + 'static>(
		&mut self, entity: &Entity<W>, select: impl Fn(&W, &App) -> S + 'static,
		mut on_change: impl FnMut(Entity<W>, &S, &mut App) + 'static,
	) -> Subscription {
		let mut selection = Selection::new(entity, select, self);
		self.observe(entity, move |entity, cx| {
			if let Some(selected) = selection.changed(&entity, cx) {
				on_change(entity, selected, cx);
			}
		})
	}
}
