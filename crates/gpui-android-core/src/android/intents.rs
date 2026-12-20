//! What the app has Android do through intents: ask the user for permissions, open the system's pickers
//! and its share sheet, and open the app. The host has these methods and the stream in
//! `SystemIntents.kt`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::android::{HostMethod, HostStream};

/// Returns the [`PermissionStatus`] of each of the permissions, by its name, and asks the user
/// nothing.
///
/// It fails with [`HostError::NoActivity`](crate::android::HostError::NoActivity) while there is no
/// Activity, which Android needs to say whether to explain a permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CheckPermissions<'a> {
	/// The names of Android's permissions, such as `android.permission.CAMERA`.
	pub permissions: &'a [&'a str],
}

impl HostMethod for CheckPermissions<'_> {
	type Output = BTreeMap<String, PermissionStatus>;

	const NAME: &'static str = "gpui.check_permissions";
}

/// Asks the user for the permissions that the app does not have, and returns the
/// [`PermissionStatus`] that each of them has then, by its name.
///
/// The app's manifest names each in a `uses-permission`: Android denies any other without asking. The
/// user is asked nothing if the app has them all. `android.permission.POST_NOTIFICATIONS`, which
/// Android has from Android 13 on, is granted before that unless the user has turned the app's
/// notifications off.
///
/// The call goes on while Android makes the Activity again, and fails with
/// [`HostError::NoActivity`](crate::android::HostError::NoActivity) if the Activity finishes first.
/// Dropping it leaves the system's dialog open.
///
/// # Examples
///
/// ```
/// use gpui::android::{AppExt, PermissionStatus, RequestPermissions};
/// use gpui::{App, TaskExt as _};
///
/// const CAMERA: &str = "android.permission.CAMERA";
///
/// fn open_camera(cx: &App) {
/// 	let request = cx.call_host(&RequestPermissions {
/// 		permissions: &[CAMERA],
/// 	});
/// 	cx.spawn(async move |_cx| {
/// 		match request.await?[CAMERA] {
/// 			PermissionStatus::Granted => { /* Open the camera. */ }
/// 			PermissionStatus::ShowRationale => { /* Say why, and let the user ask again. */ }
/// 			PermissionStatus::Denied => { /* Go on without it. */ }
/// 		}
/// 		anyhow::Ok(())
/// 	})
/// 	.detach_and_log_err(cx);
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RequestPermissions<'a> {
	/// The names of Android's permissions, such as `android.permission.CAMERA`.
	pub permissions: &'a [&'a str],
}

impl HostMethod for RequestPermissions<'_> {
	type Output = BTreeMap<String, PermissionStatus>;

	const NAME: &'static str = "gpui.request_permissions";
}

/// Whether the app has one of Android's runtime permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
	/// The app has the permission.
	Granted,
	/// The user has denied the permission, and can be asked again once the app has said why it needs
	/// it.
	ShowRationale,
	/// The app does not have the permission, and Android does not say to explain it: the user has not
	/// been asked yet, or has denied it for good. Android tells the two apart only in that a request of
	/// one denied for good asks the user nothing and returns this again.
	Denied,
}

/// Lets the user pick photos and videos in Android's photo picker, and returns their `content` URIs,
/// or none if the user picked none. It needs no permission.
///
/// An [`img`](crate::img) shows a photo from its URI, and
/// [`open_content`](crate::android::AppExt::open_content) reads it. The app can read what was
/// picked until the Activity finishes, or for longer once it keeps its access with
/// [`KeepContentAccess`](crate::android::KeepContentAccess). On a phone with no photo picker, which
/// Android 10 to 12 can be, the system's document picker takes its place.
///
/// The call goes on and fails as one of [`RequestPermissions`] does, and dropping it leaves the picker
/// open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PickMedia {
	/// What the picker shows.
	pub kind: MediaKind,
	/// How many the user can pick, which is at least 1. Android's picker has a limit of its own, which
	/// a higher one here leaves as it is.
	pub limit: u32,
}

impl HostMethod for PickMedia {
	type Output = Vec<String>;

	const NAME: &'static str = "gpui.pick_media";
}

/// What [`PickMedia`] lets the user pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
	Images,
	Videos,
	ImagesAndVideos,
}

/// Lets the user pick files in the system's document picker, and returns their `content` URIs, or
/// none if the user picked none. It needs no permission.
///
/// The app can read the files for as long as what [`PickMedia`] returns, and the call goes on and
/// fails as one of it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PickFiles<'a> {
	/// The MIME types of the files that can be picked, such as `application/pdf` or `audio/*`. Files of
	/// every type can be if there are none.
	pub mime_types: &'a [&'a str],
	/// Whether the user can pick more than one file.
	pub multiple: bool,
}

impl HostMethod for PickFiles<'_> {
	type Output = Vec<String>;

	const NAME: &'static str = "gpui.pick_files";
}

/// Opens the system's share sheet, and returns once it is asked for: Android does not say what the
/// user does there.
///
/// # Examples
///
/// ```
/// use gpui::android::{AppExt, Share};
/// use gpui::{App, TaskExt as _};
///
/// fn share_photos(photos: &[&str], cx: &App) {
/// 	let share = cx.call_host(&Share::files(photos, "image/*").with_text("From the beach"));
/// 	cx.foreground_executor().spawn(share).detach_and_log_err(cx);
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Share<'a> {
	text: Option<&'a str>,
	uris: &'a [&'a str],
	mime_type: Option<&'a str>,
	subject: Option<&'a str>,
	title: Option<&'a str>,
}

impl<'a> Share<'a> {
	/// Shares a text, such as a message or a link, as `text/plain`.
	#[must_use]
	pub const fn text(text: &'a str) -> Self {
		Self {
			text: Some(text),
			uris: &[],
			mime_type: None,
			subject: None,
			title: None,
		}
	}

	/// Shares files, which the app that the user picks is let read: their `content` URIs, and their
	/// MIME type, such as `image/*`, which says which apps the sheet shows.
	///
	/// A file that the user picked can be shared for as long as the app can read it, and a file of the
	/// app's own has a URI from a `FileProvider` in its manifest.
	#[must_use]
	pub const fn files(uris: &'a [&'a str], mime_type: &'a str) -> Self {
		Self {
			text: None,
			uris,
			mime_type: Some(mime_type),
			subject: None,
			title: None,
		}
	}

	/// Shares `text` too, such as a caption of the files, in place of any text it had.
	#[must_use]
	pub const fn with_text(self, text: &'a str) -> Self {
		Self {
			text: Some(text),
			..self
		}
	}

	/// Has what is shared be of `mime_type`, such as `text/html`, in place of the type it had.
	#[must_use]
	pub const fn with_mime_type(self, mime_type: &'a str) -> Self {
		Self {
			mime_type: Some(mime_type),
			..self
		}
	}

	/// Gives what is shared a subject, which an app for email makes the subject of its message.
	#[must_use]
	pub const fn with_subject(self, subject: &'a str) -> Self {
		Self {
			subject: Some(subject),
			..self
		}
	}

	/// Gives the share sheet's preview of the text a title, such as that of the page that a shared link
	/// opens.
	#[must_use]
	pub const fn with_title(self, title: &'a str) -> Self {
		Self {
			title: Some(title),
			..self
		}
	}
}

impl HostMethod for Share<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.share";
}

/// Opens a stream of the intents that the app is opened with: the one that starts it, as from the
/// launcher or a link, and each that its Activity is given while it runs.
///
/// An intent that comes while the app has no such stream open waits for the first that it opens, so an
/// app that opens one as it starts is given the intent that started it. One that comes while streams are
/// open goes to each of them, so a sign-in that
/// [`open_custom_tab`](crate::android::AppExt::open_custom_tab) starts can wait on a stream of its own for
/// the redirect that ends it. The app is not given an intent again when Android makes the Activity again
/// or starts it from Recents.
///
/// The links that open the app are those that an `intent-filter` of its Activity names in its
/// manifest. With `android:launchMode="singleTask"` there, a link opens the Activity that the app has,
/// and otherwise a new one over it.
///
/// # Examples
///
/// ```
/// use gpui::android::{AppExt, Intents};
/// use gpui::{App, TaskExt as _};
///
/// fn follow_links(cx: &App) {
/// 	let mut intents = cx.open_host_stream(&Intents);
/// 	cx.spawn(async move |cx| {
/// 		while let Some(intent) = intents.next().await {
/// 			if let Some(link) = intent?.data {
/// 				cx.update(|_cx| { /* Show what `link` names. */ });
/// 			}
/// 		}
/// 		anyhow::Ok(())
/// 	})
/// 	.detach_and_log_err(cx);
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Intents;

impl HostStream for Intents {
	type Item = Intent;

	const NAME: &'static str = "gpui.intents";
}

/// An Android intent that the app was opened with. Any app can send one, so what it says is not to be
/// trusted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[non_exhaustive]
pub struct Intent {
	/// What the app is asked to do, such as `android.intent.action.MAIN` from the launcher and
	/// `android.intent.action.VIEW` for a link.
	pub action: Option<String>,
	/// The URI that the app is asked to open, if there is one.
	pub data: Option<String>,
	/// The MIME type of what the intent has, such as `text/plain` for a text shared with the app.
	pub mime_type: Option<String>,
	/// The categories of the intent, such as `android.intent.category.BROWSABLE` for a link that a
	/// browser opens, in order.
	#[serde(default)]
	pub categories: Vec<String>,
	/// The URIs of the files that the intent gives the app, such as those shared with it, from its
	/// clip data and its `android.intent.extra.STREAM`, once each.
	#[serde(default)]
	pub clip_uris: Vec<String>,
	/// The extras of the intent that JSON holds, by their names: booleans, numbers, texts, and arrays
	/// of them. One of another type, such as a `Parcelable`, is left out, as is an array that holds
	/// one.
	#[serde(default)]
	pub extras: serde_json::Map<String, serde_json::Value>,
}
