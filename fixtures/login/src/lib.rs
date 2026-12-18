//! Sign-in fixture exercising Android autofill hints on email and password inputs and Credential
//! Manager passkey creation and sign-in with fixed WebAuthn JSON payloads for `example.com`.

use gpui::android::{
	AppExt, AutofillHint, CreatePasskey, GetPasskey, HostError, ImeAction, InputType,
	PasskeySignIn, SafeAreaElement, TextInputState, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Entity, Result, SharedString, Window, WindowHandle,
	WindowOptions, black, div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The WebAuthn `PublicKeyCredentialCreationOptions` that the app makes a passkey with.
pub const CREATION: &str = r#"{"challenge":"Z3B1aS1uYXRpdmUtZXhhbXBsZQ","rp":{"id":"example.com","name":"Example"},"user":{"id":"dXNlcg","name":"user@example.com","displayName":"User"},"pubKeyCredParams":[{"type":"public-key","alg":-7},{"type":"public-key","alg":-257}],"authenticatorSelection":{"residentKey":"required","userVerification":"preferred"}}"#;
/// The WebAuthn `PublicKeyCredentialRequestOptions` that the app signs in with a passkey with.
pub const REQUEST: &str = r#"{"challenge":"Z3B1aS1uYXRpdmUtZXhhbXBsZQ","rpId":"example.com","userVerification":"preferred"}"#;

/// The app's one screen.
pub struct SignIn {
	username: Entity<TextInputState>,
	password: Entity<TextInputState>,
	passkey: SharedString,
}

impl SignIn {
	fn create_passkey(cx: &mut Context<Self>) {
		let call = cx.call_host(&CreatePasskey {
			request_json: CREATION,
		});
		cx.spawn(async move |screen, cx| {
			let passkey = match call.await {
				Ok(Some(_)) => "Passkey: made".into(),
				Ok(None) => "Passkey: cancelled".into(),
				Err(error) => failed(&error),
			};
			screen.update(cx, |screen, cx| screen.show(passkey, cx))
		})
		.detach_and_log_err(cx);
	}

	fn get_passkey(cx: &mut Context<Self>) {
		let call = cx.call_host(&GetPasskey {
			request_json: REQUEST,
		});
		cx.spawn(async move |screen, cx| {
			let passkey = match call.await {
				Ok(PasskeySignIn::Signed { .. }) => "Passkey: signed in".into(),
				Ok(PasskeySignIn::Cancelled) => "Passkey: cancelled".into(),
				Ok(PasskeySignIn::NoPasskey) => "Passkey: none for example.com".into(),
				Ok(outcome) => format!("Passkey: {outcome:?}").into(),
				Err(error) => failed(&error),
			};
			screen.update(cx, |screen, cx| screen.show(passkey, cx))
		})
		.detach_and_log_err(cx);
	}

	fn show(&mut self, passkey: SharedString, cx: &mut Context<Self>) {
		self.passkey = passkey;
		cx.notify();
	}
}

fn failed(error: &HostError) -> SharedString {
	format!("Passkey: {error}").into()
}

impl Render for SignIn {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child("Sign in")
			.child(
				text_input(&self.username)
					.hint("Email address")
					.input_type(InputType::Email)
					.ime_action(ImeAction::Next)
					.autofill_hints([AutofillHint::Username, AutofillHint::EmailAddress])
					.p(px(12.))
					.bg(rgb(0xee_eeee)),
			)
			.child(
				text_input(&self.password)
					.hint("Password")
					.input_type(InputType::Password)
					.autofill_hints([AutofillHint::Password])
					.p(px(12.))
					.bg(rgb(0xee_eeee)),
			)
			.child(self.passkey.clone())
			.child(button(cx, "Make a passkey", Self::create_passkey))
			.child(button(cx, "Sign in with a passkey", Self::get_passkey))
	}
}

fn button(
	cx: &mut Context<SignIn>, label: &'static str, click: fn(&mut Context<SignIn>),
) -> impl IntoElement + use<> {
	div()
		.id(label)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(cx.listener(move |_: &mut SignIn, _: &ClickEvent, _, cx| click(cx)))
}

/// Opens the app's window, which shows the sign-in form.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<SignIn>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| SignIn {
			username: cx.new(TextInputState::new),
			password: cx.new(TextInputState::new),
			passkey: "Passkey: none asked for".into(),
		})
	})
}
