//! The files behind `content` URIs, such as those that the system's pickers return: what they are,
//! reading and writing them, and keeping the app's access to them. The host has these methods in
//! `SystemServices.kt`.

use std::fs::File;
use std::io::{self, ErrorKind};

use serde::{Deserialize, Serialize};

use crate::android::HostMethod;

/// How a host opens the files behind `content` URIs, from any thread.
pub trait ContentFiles: Send + Sync {
	/// Opens the file at the `content` URI `uri` for `mode`. It blocks until the app that has the file
	/// gives it, which can take as long as that app needs to fetch it.
	///
	/// # Errors
	///
	/// Returns an error of [`ErrorKind::NotFound`] if there is no such file, and of
	/// [`ErrorKind::PermissionDenied`] if the app may not open it for `mode`.
	fn open(&self, uri: &str, mode: ContentMode) -> io::Result<File>;
}

/// What the app does with the file at a `content` URI: what
/// [`open_content_with_mode`](crate::android::AppExt::open_content_with_mode) opens it for, and what
/// [`KeepContentAccess`] keeps its access to.
///
/// The system's document picker lets the app write a file that its provider lets be written, and the
/// photo picker lets it only read what it returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContentMode {
	#[default]
	Read,
	/// Writes the file from its start, in place of what it had.
	Write,
	/// Reads the file and writes it where it is read, keeping what is not written.
	ReadWrite,
}

/// The content files of a host that has none.
pub(crate) struct NoContentFiles;

impl ContentFiles for NoContentFiles {
	fn open(&self, uri: &str, _mode: ContentMode) -> io::Result<File> {
		Err(io::Error::new(
			ErrorKind::Unsupported,
			format!("the host opens no content URIs, such as {uri}"),
		))
	}
}

/// Returns what Android says of the file at a `content` URI. It fails if the app may not read the
/// file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct QueryContent<'a> {
	pub uri: &'a str,
}

impl HostMethod for QueryContent<'_> {
	type Output = ContentInfo;

	const NAME: &'static str = "gpui.query_content";
}

/// What Android says of the file at a `content` URI. The app that has the file says each of these, or
/// leaves it out.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Deserialize)]
#[non_exhaustive]
pub struct ContentInfo {
	/// The name that the user knows the file by, such as `notes.txt`.
	pub name: Option<String>,
	/// How many bytes the file has.
	pub size: Option<u64>,
	/// The MIME type of the file, such as `text/plain`.
	pub mime_type: Option<String>,
}

/// Keeps the app's access to the file at a `content` URI that the system's document or photo picker
/// returned, after its Activity finishes and after the app restarts, until the app lets go of it with
/// [`ReleaseContentAccess`] or the user deletes the file.
///
/// The app keeps its access to the URI, which it stores itself and reads again from there.
/// [`KeptContent`] returns the URIs that it has kept. Android lets an app keep up to 512 of them, 128
/// before Android 11, and lets go of those it kept first beyond that.
///
/// It fails for a URI that Android lets no app keep, as one of the app's own files, and for a `mode`
/// that the app was not let open the file for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KeepContentAccess<'a> {
	pub uri: &'a str,
	/// What the app keeps its access for. Keeping it again for another mode keeps both.
	pub mode: ContentMode,
}

impl HostMethod for KeepContentAccess<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.keep_content_access";
}

/// Lets go of the access to a `content` URI that [`KeepContentAccess`] kept, for every mode. The app can
/// open the file for as long as it could have without it. It fails if the app did not keep the URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ReleaseContentAccess<'a> {
	pub uri: &'a str,
}

impl HostMethod for ReleaseContentAccess<'_> {
	type Output = ();

	const NAME: &'static str = "gpui.release_content_access";
}

/// Returns the `content` URIs whose access the app has kept with [`KeepContentAccess`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KeptContent;

impl HostMethod for KeptContent {
	type Output = Vec<String>;

	const NAME: &'static str = "gpui.kept_content";
}
