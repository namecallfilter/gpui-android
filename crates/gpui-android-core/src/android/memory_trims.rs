//! Android's asks that the app free memory. The host has the stream in `SystemServices.kt`.

use serde::{Deserialize, Serialize};

use crate::android::HostStream;

/// The stream of Android's asks that the app free memory that it can do without, as
/// `ComponentCallbacks2.onTrimMemory` tells them while the stream is open. An app that keeps caches
/// it can fill again empties them, the more the higher the [`MemoryTrim`].
///
/// # Examples
///
/// ```
/// use gpui::android::{AppExt, MemoryTrim, MemoryTrims};
/// use gpui::{App, TaskExt as _};
///
/// fn trim_caches(cx: &App) {
/// 	let mut trims = cx.open_host_stream(&MemoryTrims);
/// 	cx.spawn(async move |cx| {
/// 		while let Some(trim) = trims.next().await {
/// 			if trim? >= MemoryTrim::Background {
/// 				cx.update(|_cx| { /* Empty the caches. */ });
/// 			}
/// 		}
/// 		anyhow::Ok(())
/// 	})
/// 	.detach_and_log_err(cx);
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MemoryTrims;

impl HostStream for MemoryTrims {
	type Item = MemoryTrim;

	const NAME: &'static str = "gpui.memory_trims";
}

/// How much memory Android asks the app to free, in the order of Android's `TRIM_MEMORY_` levels,
/// from the least to the most. From Android 14 on, Android asks only with
/// [`UiHidden`](Self::UiHidden) and [`Background`](Self::Background).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MemoryTrim {
	/// The app runs and the device begins to run low on memory.
	RunningModerate,
	/// The app runs and the device runs low on memory, so that it slows down.
	RunningLow,
	/// The app runs and the device is so low on memory that it kills the processes it would keep
	/// in the background.
	RunningCritical,
	/// The user can no longer see the app, which is a time to free what only its views use.
	UiHidden,
	/// The app is in the background, among the processes that Android kills last.
	Background,
	/// The app is in the background, in the middle of the processes that Android kills.
	Moderate,
	/// The app is in the background, among the processes that Android kills first.
	Complete,
}
