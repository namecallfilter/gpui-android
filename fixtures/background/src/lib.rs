//! Exercises headless background execution, Android `WorkManager` and broadcast-receiver
//! `AppMethod` calls, notification channels, deep-link notifications, and runtime notification
//! permissions.

use std::time::Duration;

use gpui::native::{
	AppExt, AppMethod, CreateNotificationChannel, HostMethod, Intents, NotificationImportance,
	NotificationStatus, PermissionStatus, PostNotification, RequestPermissions, SafeAreaElement,
};
use gpui::prelude::*;
use gpui::{
	App, Application, AsyncApp, ClickEvent, Entity, Result, SharedString, Task, Window,
	WindowHandle, WindowOptions, black, div, px, rgb, white,
};
use serde::{Deserialize, Serialize};

#[gpui::native::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The permission to post notifications, which Android has from Android 13 on.
pub const NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";

const MESSAGES: &str = "messages";
const CHECK: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
struct Check;

impl AppMethod for Check {
	type Output = i32;

	const NAME: &'static str = "background.check";
}

#[derive(Deserialize)]
struct Push {
	text: String,
	link: Option<String>,
}

impl AppMethod for Push {
	type Output = ();

	const NAME: &'static str = "background.push";
}

#[derive(Serialize)]
struct ScheduleCheck {
	seconds: u32,
}

impl HostMethod for ScheduleCheck {
	type Output = ();

	const NAME: &'static str = "background.schedule_check";
}

/// The messages that came, and the app's one screen of them.
pub struct Inbox {
	count: i32,
	last: SharedString,
	check: SharedString,
	permission: SharedString,
	link: SharedString,
}

impl Inbox {
	fn new(cx: &mut Context<Self>) -> Self {
		let mut intents = cx.open_host_stream(&Intents);
		let followed: Task<Result<()>> = cx.spawn(async move |inbox, cx| {
			while let Some(intent) = intents.next().await {
				let Some(link) = intent?.data else {
					continue;
				};
				inbox.update(cx, |inbox, cx| {
					inbox.link = format!("Opened with {link}").into();
					cx.notify();
				})?;
			}
			Ok(())
		});
		followed.detach_and_log_err(cx);
		Self {
			count: 0,
			last: "No message".into(),
			check: "Not checked".into(),
			permission: "Notifications".into(),
			link: "No link".into(),
		}
	}

	fn ask(cx: &mut Context<Self>) {
		let request = cx.call_host(&RequestPermissions {
			permissions: &[NOTIFICATIONS],
		});
		cx.spawn(async move |inbox, cx| {
			let permission = match request.await?[NOTIFICATIONS] {
				PermissionStatus::Granted => "Notifications: allowed",
				PermissionStatus::ShowRationale | PermissionStatus::Denied => {
					"Notifications: not allowed"
				}
			};
			inbox.update(cx, |inbox, cx| {
				inbox.permission = permission.into();
				cx.notify();
			})
		})
		.detach_and_log_err(cx);
	}

	fn schedule_check(cx: &mut Context<Self>) {
		let scheduled = cx.call_host(&ScheduleCheck { seconds: 5 });
		cx.spawn(async move |inbox, cx| {
			scheduled.await?;
			inbox.update(cx, |inbox, cx| inbox.show_check("Check scheduled", cx))
		})
		.detach_and_log_err(cx);
	}

	fn show_check(&mut self, check: &'static str, cx: &mut Context<Self>) {
		self.check = check.into();
		cx.notify();
	}
}

async fn check(inbox: Entity<Inbox>, cx: &mut AsyncApp) -> Result<i32> {
	inbox.update(cx, |inbox, cx| inbox.show_check("Checking", cx))?;
	let stopped = cx.on_drop(&inbox.downgrade(), |inbox, cx| {
		inbox.show_check("Check stopped", cx);
	});
	cx.background_executor().timer(CHECK).await;
	stopped.abort();
	inbox.update(cx, |inbox, cx| inbox.show_check("Checked", cx))?;
	receive(inbox, "Found by a check".to_owned(), None, cx).await
}

async fn receive(
	inbox: Entity<Inbox>, text: String, link: Option<String>, cx: &mut AsyncApp,
) -> Result<i32> {
	let count = inbox.update(cx, |inbox, cx| {
		inbox.count += 1;
		inbox.last = format!("{text}: not posted yet").into();
		cx.notify();
		inbox.count
	})?;
	let post = cx.update(|cx| {
		cx.call_host(&PostNotification {
			id: count,
			channel: MESSAGES,
			title: &format!("Message {count}"),
			text: &text,
			link: link.as_deref(),
		})
	})?;
	let posted = match post.await? {
		NotificationStatus::Posted => "posted",
		NotificationStatus::Blocked => "not allowed to post",
	};
	inbox.update(cx, |inbox, cx| {
		inbox.last = format!("{text}: {posted}").into();
		cx.notify();
	})?;
	Ok(count)
}

impl Render for Inbox {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
			.child(self.link.clone())
			.child(format!("Messages: {}", self.count))
			.child(self.last.clone())
			.child(self.check.clone())
			.child(button(cx, "Check in 5 seconds", Self::schedule_check))
			.child(self.permission.clone())
			.child(button(cx, "Allow notifications", Self::ask))
	}
}

fn button(
	cx: &mut Context<Inbox>, label: &'static str, click: fn(&mut Context<Inbox>),
) -> impl IntoElement + use<> {
	div()
		.id(label)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(cx.listener(move |_, _: &ClickEvent, _, cx| click(cx)))
}

/// Opens the app's window, with no messages, and registers what the app's Android code calls.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Inbox>> {
	cx.spawn({
		let channel = cx.call_host(&CreateNotificationChannel {
			id: MESSAGES,
			name: "Messages",
			description: Some("What was sent to you"),
			importance: NotificationImportance::High,
		});
		async move |_| channel.await
	})
	.detach_and_log_err(cx);

	let inbox = cx.new(Inbox::new);
	cx.register_method({
		let inbox = inbox.clone();
		move |_: Check, cx| {
			let inbox = inbox.clone();
			cx.spawn(async move |cx| check(inbox, cx).await)
		}
	});
	cx.register_method({
		let inbox = inbox.clone();
		move |Push { text, link }: Push, cx| {
			let inbox = inbox.clone();
			cx.spawn(async move |cx| receive(inbox, text, link, cx).await.map(drop))
		}
	});
	cx.open_window(WindowOptions::default(), |_, _| inbox)
}
