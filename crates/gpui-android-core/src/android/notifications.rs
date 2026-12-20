//! Android's notifications and their channels, which need no Activity. The host has these methods in
//! `Notifications.kt`.

use serde::{Deserialize, Serialize};

use crate::android::HostMethod;

/// Creates a notification channel, or gives the one that the app has with this id another name and
/// description.
///
/// The user sees the app's channels in Android's settings, and decides there how each one's notifications
/// are shown. So the importance of a channel that was created before is the user's, also after the app
/// deletes the channel and creates it again. An app can create its channels each time it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct CreateNotificationChannel<'a> {
	/// What [`PostNotification::channel`] names the channel by.
	pub id: &'a str,
	/// What the user sees the channel as.
	pub name: &'a str,
	/// What the channel's notifications are about, for the user.
	pub description: Option<&'a str>,
	/// How much the channel's notifications interrupt the user, until they decide that themselves.
	pub importance: NotificationImportance,
}

impl<'a> CreateNotificationChannel<'a> {
	/// A channel with no description.
	#[must_use]
	pub const fn new(id: &'a str, name: &'a str, importance: NotificationImportance) -> Self {
		Self {
			id,
			name,
			description: None,
			importance,
		}
	}

	/// Tells the user what the channel's notifications are about, or nothing with `None`.
	#[must_use]
	pub fn with_description(self, description: impl Into<Option<&'a str>>) -> Self {
		Self {
			description: description.into(),
			..self
		}
	}
}

impl HostMethod for CreateNotificationChannel<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.create_notification_channel";
}

/// How much the notifications of a channel interrupt the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum NotificationImportance {
	/// They are only in the notification shade, below the others.
	Min,
	/// They make no sound.
	Low,
	/// They make a sound.
	Default,
	/// They make a sound and are shown over what is on the screen.
	High,
}

/// Deletes the notification channel `id` with the notifications that are shown in it. The app may have no
/// such channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DeleteNotificationChannel<'a> {
	pub id: &'a str,
}

impl HostMethod for DeleteNotificationChannel<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.delete_notification_channel";
}

/// Shows a notification, in place of the app's that has the same id, and returns whether the user lets the
/// app.
///
/// From Android 13 on the app needs the permission `android.permission.POST_NOTIFICATIONS`, which its
/// manifest names and a [`RequestPermissions`](crate::android::RequestPermissions) asks the user for. That
/// needs an Activity, and this does not: an app that may not post finds out from what this returns.
///
/// The `application` of the manifest names the icon, a drawable of which Android shows only the alpha, in
/// `meta-data` with the name `io.github.namecallfilter.gpui.notification_icon` and the drawable as its
/// `android:resource`. The call fails with [`HostError::Failed`](crate::android::HostError::Failed) if it
/// does not, and if the channel is not created.
///
/// # Examples
///
/// ```
/// use gpui::android::{
/// 	AppExt, CreateNotificationChannel, NotificationImportance, NotificationStatus,
/// 	PostNotification,
/// };
/// use gpui::{App, TaskExt as _};
///
/// fn message_received(cx: &App) {
/// 	let channel = cx.call_host(&CreateNotificationChannel::new(
/// 		"messages",
/// 		"Messages",
/// 		NotificationImportance::High,
/// 	));
/// 	let post = cx.call_host(
/// 		&PostNotification::new(7, "messages", "Ada", "Are you there?")
/// 			.with_link("com.example.chat://messages/7"),
/// 	);
/// 	cx.spawn(async move |_cx| {
/// 		channel.await?;
/// 		match post.await? {
/// 			NotificationStatus::Posted => {}
/// 			NotificationStatus::Blocked => { /* Say so when the app is next open. */ }
/// 		}
/// 		anyhow::Ok(())
/// 	})
/// 	.detach_and_log_err(cx);
/// }
/// ```
///
/// The host's `GpuiHost.customizeNotification` sets up each notification further, such as with
/// actions or a large icon, before it is posted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct PostNotification<'a> {
	/// What tells the notification from the app's others.
	pub id: i32,
	/// The id of the channel that the notification is in.
	pub channel: &'a str,
	pub title: &'a str,
	/// The text under the title, of which the user sees the first line until they expand the notification.
	pub text: &'a str,
	/// What a tap on the notification opens the app with: the `data` of an
	/// [`Intent`](crate::android::Intent) that the app's [`Intents`](crate::android::Intents) give, whose
	/// action is `android.intent.action.VIEW`. The URI can be of any scheme, as the tap goes to the app's
	/// own Activity, the one that the launcher starts, and to no other app. With no link, a tap opens the app
	/// as the launcher does.
	///
	/// An app that posts links gives that Activity `android:launchMode="singleTask"` in its manifest. Without
	/// it, once a link has started the Activity, the launcher's icon or a notification with no link opens
	/// another over it.
	pub link: Option<&'a str>,
}

impl<'a> PostNotification<'a> {
	/// A notification with no link, whose tap opens the app as the launcher does.
	#[must_use]
	pub const fn new(id: i32, channel: &'a str, title: &'a str, text: &'a str) -> Self {
		Self {
			id,
			channel,
			title,
			text,
			link: None,
		}
	}

	/// Has a tap on the notification open the app with `link`, as [`link`](Self::link) says, or
	/// as the launcher does with `None`.
	#[must_use]
	pub fn with_link(self, link: impl Into<Option<&'a str>>) -> Self {
		Self {
			link: link.into(),
			..self
		}
	}
}

impl HostMethod for PostNotification<'_> {
	type Output = NotificationStatus;

	const NAME: &'static str = "gpui.post_notification";
}

/// Whether a [`PostNotification`] showed its notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationStatus {
	/// Android has the notification, and shows it as the user wants its channel's shown.
	Posted,
	/// Nothing is shown: the app does not have the permission, or the user has turned off its notifications
	/// or those of the channel.
	Blocked,
}

/// Takes away the app's notification `id`, which the user may have dismissed already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CancelNotification {
	pub id: i32,
}

impl HostMethod for CancelNotification {
	type Output = ();

	const NAME: &'static str = "gpui.cancel_notification";
}
