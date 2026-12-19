use gpui::android::{
	AccessibleElement, AppExt, AutofillHint, CreatePasskey, GetPasskey, HostError, ImeAction,
	InputType, LiveRegion, PasskeySignIn, Role, TextInputState,
};
use gpui::components::{Button, MaterialShape, Slider, TextField, Theme, TypeStyleExt};
use gpui::material_symbols::{
	CANCEL, CHECK_CIRCLE, ERROR, HISTORY, INFO, LOCK, LOCK_OPEN, LOGIN, PERSON, SYNC,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Div, Entity, ReadGlobal, ScrollHandle, SharedString, Subscription, Svg,
	Window, div, px,
};
use serde_json::json;

use crate::badge::shaped;
use crate::journal::Journal;
use crate::metric::{Metric, snapped};

// Fixed demo challenge for example.com; without Digital Asset Links, Android Credential Manager
// rejects these requests and the UI surfaces the error.
const SIGN_IN: &str = r#"{"challenge":"dHJhY2tlci1kZW1vLWNoYWxsZW5nZQ","rpId":"example.com","userVerification":"preferred"}"#;

pub struct Profile {
	journal: Entity<Journal>,
	name: Entity<TextInputState>,
	email: Entity<TextInputState>,
	passkey: Passkey,
	scroll: ScrollHandle,
	_inputs: [Subscription; 3],
}

#[derive(Debug, Clone, PartialEq)]
enum Passkey {
	Unasked,
	Waiting,
	Created,
	SignedIn,
	Cancelled,
	Missing,
	Failed(SharedString),
}

impl Passkey {
	fn icon(&self) -> Svg {
		match self {
			Self::Unasked => LOCK.svg(),
			Self::Waiting => SYNC.svg(),
			Self::Created => CHECK_CIRCLE.svg_filled(),
			Self::SignedIn => LOCK_OPEN.svg(),
			Self::Cancelled => CANCEL.svg(),
			Self::Missing => INFO.svg(),
			Self::Failed(_) => ERROR.svg(),
		}
	}

	fn text(&self) -> SharedString {
		match self {
			Self::Unasked => "No passkey asked for yet".into(),
			Self::Waiting => "Waiting for Credential Manager…".into(),
			Self::Created => "Made a passkey for example.com".into(),
			Self::SignedIn => "Signed in with your passkey".into(),
			Self::Cancelled => "The passkey request was cancelled".into(),
			Self::Missing => "There's no passkey for example.com yet. Create one first.".into(),
			Self::Failed(error) => format!("Credential Manager couldn't finish: {error}").into(),
		}
	}
}

impl Profile {
	/// The profile, whose goals are `journal`'s and which scrolls with `scroll`.
	pub fn new(journal: Entity<Journal>, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
		let name = cx.new(TextInputState::new);
		let email = cx.new(TextInputState::new);
		Self {
			_inputs: [
				cx.observe(&name, |_, _, cx| cx.notify()),
				cx.observe(&email, |_, _, cx| cx.notify()),
				cx.observe(&journal, |_, _, cx| cx.notify()),
			],
			journal,
			name,
			email,
			passkey: Passkey::Unasked,
			scroll,
		}
	}

	/// The name and the email that the user has entered.
	pub fn account(&self, cx: &App) -> (String, String) {
		(
			self.name.read(cx).text().to_string(),
			self.email.read(cx).text().to_string(),
		)
	}

	pub fn restore(&mut self, name: String, email: String, cx: &mut Context<Self>) {
		self.name
			.update(cx, |input, cx| input.replace_text(name, cx));
		self.email
			.update(cx, |input, cx| input.replace_text(email, cx));
	}

	fn create_passkey(&mut self, cx: &mut Context<Self>) {
		let (name, email) = self.account(cx);
		let user = if email.is_empty() {
			"you@example.com".to_owned()
		} else {
			email
		};
		let display = if name.is_empty() { user.clone() } else { name };
		let request = json!({
			"challenge": "dHJhY2tlci1kZW1vLWNoYWxsZW5nZQ",
			"rp": { "id": "example.com", "name": "Tracker" },
			"user": { "id": "dHJhY2tlci11c2Vy", "name": user, "displayName": display },
			"pubKeyCredParams": [
				{ "type": "public-key", "alg": -7 },
				{ "type": "public-key", "alg": -257 },
			],
			"authenticatorSelection": { "residentKey": "required", "userVerification": "preferred" },
		})
		.to_string();
		let call = cx.call_host(&CreatePasskey {
			request_json: &request,
		});
		self.show(Passkey::Waiting, cx);
		cx.spawn(async move |profile, cx| {
			let passkey = match call.await {
				Ok(Some(_)) => Passkey::Created,
				Ok(None) => Passkey::Cancelled,
				Err(error) => failed(&error),
			};
			profile.update(cx, |profile, cx| profile.show(passkey, cx))
		})
		.detach_and_log_err(cx);
	}

	fn sign_in(&mut self, cx: &mut Context<Self>) {
		let call = cx.call_host(&GetPasskey {
			request_json: SIGN_IN,
		});
		self.show(Passkey::Waiting, cx);
		cx.spawn(async move |profile, cx| {
			let passkey = match call.await {
				Ok(PasskeySignIn::Signed { .. }) => Passkey::SignedIn,
				Ok(PasskeySignIn::NoPasskey) => Passkey::Missing,
				Ok(PasskeySignIn::Cancelled) => Passkey::Cancelled,
				Ok(outcome) => Passkey::Failed(format!("{outcome:?}").into()),
				Err(error) => failed(&error),
			};
			profile.update(cx, |profile, cx| profile.show(passkey, cx))
		})
		.detach_and_log_err(cx);
	}

	fn show(&mut self, passkey: Passkey, cx: &mut Context<Self>) {
		self.passkey = passkey;
		cx.notify();
	}

	fn header(&self, window: &Window, cx: &App) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let (name, email) = self.account(cx);
		let initials: String = name
			.split_whitespace()
			.filter_map(|word| word.chars().next())
			.take(2)
			.flat_map(char::to_uppercase)
			.collect();
		let avatar = shaped(MaterialShape::Cookie9Sided, px(72.))
			.flex()
			.items_center()
			.justify_center()
			.bg(scheme.primary_container)
			.text_color(scheme.on_primary_container)
			.accessibility(|a| a.role(Role::Image).label("Your picture"))
			.child(if initials.is_empty() {
				PERSON
					.svg_filled()
					.size(px(36.))
					.text_color(scheme.on_primary_container)
					.into_any_element()
			} else {
				div()
					.type_style(type_scale.headline_small_emphasized)
					.child(initials)
					.into_any_element()
			});
		div()
			.flex()
			.items_center()
			.gap(px(16.))
			.child(avatar)
			.child(
				div()
					.flex_1()
					.flex()
					.flex_col()
					.child(div().type_style(type_scale.title_large_emphasized).child(
						if name.is_empty() {
							"Your name".to_owned()
						} else {
							name
						},
					))
					.child(
						div()
							.type_style(type_scale.body_medium)
							.text_color(scheme.on_surface_variant)
							.child(if email.is_empty() {
								"Add an email to make a passkey for it".to_owned()
							} else {
								email
							}),
					),
			)
	}

	fn account_card(&self, window: &Window, cx: &App) -> Div {
		card("Account", window, cx)
			.child(
				TextField::filled("name", &self.name)
					.label("Name")
					.placeholder("Your name")
					.single_line()
					.ime_action(ImeAction::Next)
					.configure_input(|input| {
						input
							.test_tag("name")
							.autofill_hints([AutofillHint::PersonName])
					}),
			)
			.child(
				TextField::filled("email", &self.email)
					.label("Email")
					.placeholder("you@example.com")
					.single_line()
					.input_type(InputType::Email)
					.ime_action(ImeAction::Done)
					.supporting_text("Autofill can fill this in from your accounts")
					.configure_input(|input| {
						input
							.test_tag("email")
							.autofill_hints([AutofillHint::EmailAddress, AutofillHint::Username])
					}),
			)
	}

	fn passkey_card(&self, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let waiting = self.passkey == Passkey::Waiting;
		let color = match self.passkey {
			Passkey::Failed(_) => scheme.error,
			Passkey::Created | Passkey::SignedIn => scheme.primary,
			_ => scheme.on_surface_variant,
		};
		card("Passkey", window, cx)
			.child(
				div()
					.type_style(theme.typography.body_medium)
					.text_color(scheme.on_surface_variant)
					.child(
						"Sign in with your fingerprint, face or screen lock instead of a password.",
					),
			)
			.child(
				div()
					.flex()
					.items_center()
					.gap(px(12.))
					.p(px(12.))
					.rounded(px(16.))
					.bg(scheme.surface_container_highest)
					.text_color(color)
					.accessibility(|a| a.live_region(LiveRegion::Polite))
					.child(self.passkey.icon().size(px(24.)).text_color(color))
					.child(
						div()
							.flex_1()
							.type_style(theme.typography.body_medium)
							.child(self.passkey.text()),
					),
			)
			.child(
				div()
					.flex()
					.flex_wrap()
					.gap(px(8.))
					.child(
						Button::tonal("create-passkey", "Create passkey")
							.icon(LOCK.svg())
							.disabled(waiting)
							.on_click(cx.listener(|profile, _, _, cx| profile.create_passkey(cx))),
					)
					.child(
						Button::outlined("sign-in", "Sign in")
							.icon(LOGIN.svg())
							.disabled(waiting)
							.on_click(cx.listener(|profile, _, _, cx| profile.sign_in(cx))),
					),
			)
	}

	fn goals_card(&self, window: &Window, cx: &Context<Self>) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let goals = self.journal.read(cx).goals();
		let sliders = Metric::ALL.into_iter().enumerate().map(|(index, metric)| {
			let (label, range, step) = match metric {
				Metric::Sleep => ("Sleep a night", 5.0..=10.0, 0.5),
				Metric::Steps => ("Steps a day", 2_000.0..=20_000.0, 500.),
				Metric::Spend => ("Daily budget", 10.0..=200.0, 5.),
			};
			let goal = goals.of(metric);
			div()
				.flex()
				.flex_col()
				.child(
					div()
						.flex()
						.justify_between()
						.type_style(theme.typography.body_large)
						.child(label)
						.child(
							div()
								.text_color(metric.accent(&scheme))
								.type_style(theme.typography.title_medium_emphasized)
								.child(metric.amount(goal)),
						),
				)
				.child(
					Slider::new(("goal", index), label, goal)
						.range(range)
						.on_change(cx.listener(move |profile, &goal: &f32, _, cx| {
							profile.journal.update(cx, |journal, cx| {
								journal.set_goal(metric, snapped(goal, step), cx);
							});
						})),
				)
		});
		card("Daily goals", window, cx).children(sliders)
	}

	fn kept(window: &Window, cx: &App) -> Div {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		div()
			.flex()
			.gap(px(12.))
			.px(px(4.))
			.text_color(scheme.on_surface_variant)
			.child(
				HISTORY
					.svg()
					.size(px(20.))
					.text_color(scheme.on_surface_variant),
			)
			.child(
				div()
					.flex_1()
					.min_w(px(0.))
					.type_style(theme.typography.body_small)
					.child(
						"Your tab, date range, account, goals and the entry you're writing come back \
						 after Android closes Tracker in the background.",
					),
			)
	}
}

impl Render for Profile {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let sections: [AnyElement; 5] = [
			self.header(window, cx).into_any_element(),
			self.account_card(window, cx).into_any_element(),
			self.passkey_card(window, cx).into_any_element(),
			self.goals_card(window, cx).into_any_element(),
			Self::kept(window, cx).into_any_element(),
		];
		div()
			.id("profile")
			.track_scroll(&self.scroll)
			.flex_1()
			.min_h(px(0.))
			.overflow_y_scroll()
			.child(
				div()
					.flex()
					.flex_col()
					.gap(px(16.))
					.px(px(16.))
					.pt(px(8.))
					.pb(px(32.))
					.children(sections),
			)
	}
}

fn card(title: &'static str, window: &Window, cx: &App) -> Div {
	let theme = Theme::global(cx);
	let scheme = theme.colors.scheme(window);
	div()
		.flex()
		.flex_col()
		.gap(px(16.))
		.p(px(20.))
		.rounded(theme.shapes.extra_large)
		.bg(scheme.surface_container_low)
		.child(
			div()
				.type_style(theme.typography.title_medium_emphasized)
				.accessibility(|a| a.role(Role::Heading))
				.child(title),
		)
}

fn failed(error: &HostError) -> Passkey {
	Passkey::Failed(error.to_string().into())
}
