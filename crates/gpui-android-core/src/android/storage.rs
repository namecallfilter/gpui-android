//! Where the app keeps what it stores: its directories, its preferences, and secrets that Android's
//! Keystore encrypts. The host has these methods in `Storage.kt`, and runs them off the main thread
//! and one at a time, in the order the app called them, so a read returns what a write before it
//! wrote.

use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::android::HostMethod;

/// Returns the app's directories, which only the app can read and write, and which Android deletes
/// with the app. They are fixed for as long as the app is installed, so an app asks once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AppDirs;

impl HostMethod for AppDirs {
	type Output = Dirs;

	const NAME: &'static str = "gpui.app_dirs";
}

/// The directories of the app.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[non_exhaustive]
pub struct Dirs {
	/// Where the app keeps its files, which Android's Auto Backup backs up unless the app's manifest
	/// says not to. It is `Context.getFilesDir`.
	pub files: PathBuf,
	/// Where the app keeps files that it can make again, which Android deletes when the device runs
	/// low on storage. It is `Context.getCacheDir`.
	pub cache: PathBuf,
	/// Where the app keeps files that are not to be backed up, such as those that only make sense on
	/// this device. It is `Context.getNoBackupFilesDir`.
	pub no_backup: PathBuf,
	/// Where the app keeps its files on the device's shared storage, which may be larger, or `None`
	/// while that storage is not mounted. It is `Context.getExternalFilesDir(null)`.
	pub external_files: Option<PathBuf>,
	/// Where the app keeps files that it can make again on the device's shared storage, or `None`
	/// while that storage is not mounted. It is `Context.getExternalCacheDir`.
	pub external_cache: Option<PathBuf>,
}

/// Returns the text stored as `key` in the app's preferences, or `None` if there is none.
///
/// The preferences are Android's `SharedPreferences` of the name
/// `io.github.namecallfilter.gpui.preferences`, so the app's Android code reads and writes the same
/// ones. Each is a text: the app stores a number or a struct as its text or as JSON. The call fails if
/// the app's Android code stored something else as `key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadPreference<'a> {
	pub key: &'a str,
}

impl HostMethod for ReadPreference<'_> {
	type Output = Option<String>;

	const NAME: &'static str = "gpui.read_preference";
}

/// Stores `value` as `key` in the app's preferences, in place of what was there, or removes `key`
/// with `None`. It returns once the preferences are written to disk.
///
/// Android's Auto Backup backs the preferences up, unless the app's manifest says not to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct WritePreference<'a> {
	pub key: &'a str,
	pub value: Option<&'a str>,
}

impl HostMethod for WritePreference<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.write_preference";
}

/// Returns the secret stored as `key` with [`WriteSecret`], or `None` if there is none.
///
/// The call fails if the secret cannot be decrypted, as when its file was changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReadSecret<'a> {
	pub key: &'a str,
}

impl HostMethod for ReadSecret<'_> {
	type Output = Option<String>;

	const NAME: &'static str = "gpui.read_secret";
}

/// Stores the secret `value` as `key`, in place of the one that was there, or removes the secret
/// `key` with `None`. It returns once the secret is written to disk.
///
/// The secret is encrypted with AES-GCM under a key that Android's Keystore keeps for the app and does
/// not let out of it, in hardware where the device has that, and stored in a file of the app's
/// [`no_backup`](Dirs::no_backup) directory. So it is not backed up, and is lost with the app's data.
/// It is for a token or a password, which the app can get again: a secret that the user would miss
/// belongs on a server.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub struct WriteSecret<'a> {
	pub key: &'a str,
	pub value: Option<&'a str>,
}

impl Debug for WriteSecret<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WriteSecret")
			.field("key", &self.key)
			.field("value", &self.value.map(|_| "[redacted]"))
			.finish()
	}
}

impl HostMethod for WriteSecret<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.write_secret";
}
