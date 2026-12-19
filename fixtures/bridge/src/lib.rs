//! Exercises custom Rust-to-Kotlin `HostMethod` and `HostStream` bridge calls (device SDK lookup,
//! battery-level stream, battery-threshold wait, Activity confirmation dialog, bytes returned as
//! they are, a failure with a code) and panic-stack reporting from a background thread.

use std::thread;

use gpui::android::{AppExt, HostBytes, HostError, HostMethod, HostStream, SafeAreaElement};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Result, SharedString, Task, Window, WindowHandle, WindowOptions,
	black, div, px, rgb, white,
};
use serde::{Deserialize, Serialize};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The level that the app waits for, in percent.
pub const CHARGED: u32 = 80;

#[derive(Serialize)]
struct GetDevice;

#[derive(Deserialize)]
struct Device {
	sdk: u32,
}

impl HostMethod for GetDevice {
	type Output = Device;

	const NAME: &'static str = "bridge.device";
}

#[derive(Serialize)]
struct GetSignature;

impl HostMethod for GetSignature {
	type Output = HostBytes;

	const NAME: &'static str = "bridge.signature";
}

#[derive(Serialize)]
struct Unlock;

impl HostMethod for Unlock {
	type Output = ();

	const NAME: &'static str = "bridge.unlock";
}

#[derive(Serialize)]
struct BatteryLevels;

impl HostStream for BatteryLevels {
	type Item = u32;

	const NAME: &'static str = "bridge.battery_levels";
}

#[derive(Serialize)]
struct WaitForBattery {
	level: u32,
}

impl HostMethod for WaitForBattery {
	type Output = u32;

	const NAME: &'static str = "bridge.wait_for_battery";
}

#[derive(Serialize)]
struct Confirm<'a> {
	question: &'a str,
}

impl HostMethod for Confirm<'_> {
	type Output = bool;

	const NAME: &'static str = "bridge.confirm";
}

struct Line {
	text: SharedString,
	request: Option<Task<()>>,
}

impl Line {
	fn new(text: &'static str) -> Self {
		Self {
			text: text.into(),
			request: None,
		}
	}

	fn end(&mut self, text: String) {
		*self = Self {
			text: text.into(),
			request: None,
		};
	}
}

/// The app's one screen.
pub struct Screen {
	device: Line,
	signature: Line,
	unlock: Line,
	battery: Line,
	charge: Line,
	answer: Line,
}

impl Screen {
	fn new(cx: &mut Context<Self>) -> Self {
		let mut screen = Self {
			device: Line::new("Android"),
			signature: Line::new("Signature"),
			unlock: Line::new("Unlock"),
			battery: Line::new("Battery: not watched"),
			charge: Line::new("Charge: not awaited"),
			answer: Line::new("Answer: not asked"),
		};
		screen.device.request = Some(call(cx, &GetDevice, |screen, device| {
			screen.device.end(match device {
				Ok(device) => format!("Android API {}", device.sdk),
				Err(error) => format!("Android: {error}"),
			});
		}));
		screen.signature.request = Some(call(cx, &GetSignature, |screen, signature| {
			screen.signature.end(match signature {
				Ok(HostBytes(bytes)) => format!("Signature: {bytes:?}"),
				Err(error) => format!("Signature: {error}"),
			});
		}));
		screen.unlock.request = Some(call(cx, &Unlock, |screen, unlocked| {
			screen.unlock.end(match unlocked {
				Err(HostError::Coded {
					code,
					message,
					details,
				}) => format!("Unlock: {code}, {message}, {}", details.unwrap_or_default()),
				other => format!("Unlock: {other:?}"),
			});
		}));
		screen
	}

	fn watch_battery(&mut self, cx: &mut Context<Self>) {
		let mut levels = cx.open_host_stream(&BatteryLevels);
		self.battery.request = Some(cx.spawn(async move |screen, cx| {
			while let Some(level) = levels.next().await {
				let text = match level {
					Ok(level) => format!("Battery: {level}%"),
					Err(error) => format!("Battery: {error}"),
				};
				let shown = screen.update(cx, |screen, cx| {
					screen.battery.text = text.into();
					cx.notify();
				});
				if shown.is_err() {
					return;
				}
			}
		}));
	}

	fn await_charge(&mut self, cx: &mut Context<Self>) {
		let wait = call(cx, &WaitForBattery { level: CHARGED }, |screen, level| {
			screen.charge.end(match level {
				Ok(level) => format!("Charge: reached {level}%"),
				Err(error) => format!("Charge: {error}"),
			});
		});
		self.charge = Line {
			text: "Charge: waiting".into(),
			request: Some(wait),
		};
	}

	fn ask(&mut self, cx: &mut Context<Self>) {
		let confirm = Confirm {
			question: "Is it raining?",
		};
		let ask = call(cx, &confirm, |screen, answer| {
			screen.answer.end(match answer {
				Ok(true) => "Answer: yes".to_owned(),
				Ok(false) => "Answer: no".to_owned(),
				Err(error) => format!("Answer: {error}"),
			});
		});
		self.answer = Line {
			text: "Answer: asking".into(),
			request: Some(ask),
		};
	}
}

fn call<M: HostMethod>(
	cx: &mut Context<Screen>, method: &M,
	show: impl FnOnce(&mut Screen, Result<M::Output, HostError>) + 'static,
) -> Task<()>
where
	M::Output: 'static,
{
	let call = cx.call_host(method);
	cx.spawn(async move |screen, cx| {
		let result = call.await;
		// A screen that is gone shows nothing.
		let _: Result<()> = screen.update(cx, |screen, cx| {
			show(screen, result);
			cx.notify();
		});
	})
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let battery = if self.battery.request.is_some() {
			button(cx, "battery", "Stop watching", |screen, _| {
				screen.battery = Line::new("Battery: not watched");
			})
		} else {
			button(cx, "battery", "Watch", Self::watch_battery)
		};
		let charge = if self.charge.request.is_some() {
			button(cx, "charge", "Stop waiting", |screen, _| {
				screen.charge = Line::new("Charge: not awaited");
			})
		} else {
			button(cx, "charge", "Wait", Self::await_charge)
		};
		div()
			.flex()
			.flex_col()
			.items_start()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p(px(16.))
			.bg(white())
			.text_color(black())
			.child(self.device.text.clone())
			.child(self.battery.text.clone())
			.child(battery)
			.child(self.charge.text.clone())
			.child(charge)
			.child(self.answer.text.clone())
			.child(button(cx, "answer", "Ask", Self::ask))
			.child(button(cx, "panic", "Panic", |_, _| {
				thread::Builder::new()
					.name("worker".to_owned())
					.spawn(|| panic!("the worker gave up"))
					.expect("Android lets an app start a thread");
			}))
			.child(self.signature.text.clone())
			.child(self.unlock.text.clone())
	}
}

fn button(
	cx: &mut Context<Screen>, id: &'static str, label: &'static str,
	click: fn(&mut Screen, &mut Context<Screen>),
) -> impl IntoElement + use<> {
	div()
		.id(id)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(
			cx.listener(move |screen: &mut Screen, _: &ClickEvent, _, cx| {
				click(screen, cx);
				cx.notify();
			}),
		)
}

/// Opens the app's window, with the Android version, the signature and the unlock asked for and
/// nothing else.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Screen::new))
}
