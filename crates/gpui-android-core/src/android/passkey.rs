//! Passkeys, which Android's Credential Manager makes and signs in with. The host has these methods
//! in `Passkeys.kt`.
//!
//! Each call shows the Credential Manager's sheet over the Activity that shows the app, and the
//! user's choice in it comes back even if Android makes that Activity again meanwhile. The website
//! that a passkey is for has to name the app in its Digital Asset Links. Before Android 14 the
//! Credential Manager needs Google Play services, which the app's Android code brings in with
//! `androidx.credentials:credentials-play-services-auth`. A call that fails otherwise fails with the
//! Credential Manager's exception.

use std::fmt::{self, Debug, Formatter};

use serde::{Deserialize, Serialize};

use crate::android::HostMethod;

/// Asks the user to make a passkey for their account on the website whose server gave
/// `request_json`, the JSON of WebAuthn's `PublicKeyCredentialCreationOptions`. Returns the JSON of
/// the new passkey's registration, which the server checks and keeps, or `None` if the user closed
/// the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct CreatePasskey<'a> {
	pub request_json: &'a str,
}

impl<'a> CreatePasskey<'a> {
	/// Asks with the `request_json` that the website's server gave.
	#[must_use]
	pub const fn new(request_json: &'a str) -> Self {
		Self { request_json }
	}
}

impl HostMethod for CreatePasskey<'_> {
	type Output = Option<String>;

	const NAME: &'static str = "gpui.create_passkey";
}

/// Asks the user to sign in with one of their passkeys for the website whose server gave
/// `request_json`, the JSON of WebAuthn's `PublicKeyCredentialRequestOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct GetPasskey<'a> {
	pub request_json: &'a str,
}

impl<'a> GetPasskey<'a> {
	/// Asks with the `request_json` that the website's server gave.
	#[must_use]
	pub const fn new(request_json: &'a str) -> Self {
		Self { request_json }
	}
}

impl HostMethod for GetPasskey<'_> {
	type Output = PasskeySignIn;

	const NAME: &'static str = "gpui.get_passkey";
}

/// How a [`GetPasskey`] ended.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
#[non_exhaustive]
pub enum PasskeySignIn {
	/// The user chose a passkey, which signed the server's challenge. `response_json` is the JSON
	/// of the signature, which the server checks to sign the user in.
	Signed { response_json: String },
	/// The user closed the sheet.
	Cancelled,
	/// The Credential Manager has no passkey for the website to offer, so no sheet showed.
	NoPasskey,
}

impl Debug for PasskeySignIn {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::Signed { response_json: _ } => f
				.debug_struct("Signed")
				.field("response_json", &"[redacted]")
				.finish(),
			Self::Cancelled => f.write_str("Cancelled"),
			Self::NoPasskey => f.write_str("NoPasskey"),
		}
	}
}
