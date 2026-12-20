use std::time::Duration;

use gpui::android::{
	AppExt, CreateNotificationChannel, Intents, NotificationImportance, NotificationStatus,
	PostNotification, RequestPermissions,
};
use gpui::components::{Links, Navigator, Route as _};
use gpui::{App, Entity, Result, Task, TaskExt as _, WeakEntity};

use crate::Screen;
use crate::conversation::{Body, Conversation, ConversationId};

const CHANNEL: &str = "messages";
const PERMISSION: &str = "android.permission.POST_NOTIFICATIONS";
// Long enough for the user to background the app before the notification arrives.
const DELAY: Duration = Duration::from_secs(2);

/// Creates the channel of messages, or names it again if the app has it.
pub fn create_channel(cx: &App) {
	let create = cx.call_host(
		&CreateNotificationChannel::new(CHANNEL, "Messages", NotificationImportance::High)
			.with_description("New messages in your conversations"),
	);
	cx.foreground_executor()
		.spawn(create)
		.detach_and_log_err(cx);
}

fn link(id: ConversationId) -> String {
	format!("gpui-chat://conversation/{id}")
}

fn links(conversations: &[Entity<Conversation>], cx: &App) -> Links<Screen> {
	let known: Vec<(ConversationId, Entity<Conversation>)> = conversations
		.iter()
		.map(|conversation| (conversation.read(cx).id(), conversation.clone()))
		.collect();
	Links::new().link("gpui-chat://conversation/{id}", move |link| {
		let id = ConversationId(link.get("id")?.parse().ok()?);
		let (_, conversation) = known.iter().find(|(known, _)| *known == id)?;
		Some(Screen::Thread(conversation.clone()))
	})
}

/// Opens the conversation of each link that opens the app, as a tap on a notification gives,
/// over the inbox, which back goes to.
pub fn follow_links(
	navigator: WeakEntity<Navigator<Screen>>, conversations: &[Entity<Conversation>], cx: &App,
) -> Task<Result<()>> {
	let links = links(conversations, cx);
	let mut intents = cx.open_host_stream(&Intents);
	cx.spawn(async move |cx| {
		while let Some(intent) = intents.next().await {
			if let Some(route) = intent?.data.and_then(|link| links.route(&link)) {
				navigator.update(cx, |navigator, cx| navigator.set_stack(route.stack(), cx))?;
			}
		}
		Ok(())
	})
}

/// Asks the user to let the app post notifications, and then has the first member of
/// `conversation` send `text` a moment later, with a notification that opens the conversation.
pub fn simulate(
	conversation: Entity<Conversation>, text: &'static str, cx: &App,
) -> Task<Result<NotificationStatus>> {
	let asked = cx.call_host(&RequestPermissions {
		permissions: &[PERMISSION],
	});
	let timer = cx.background_executor().clone();
	cx.spawn(async move |cx| {
		// Android says whether the user lets the app post once it is posted.
		asked.await?;
		timer.timer(DELAY).await;
		let posted = conversation.update(cx, |conversation, cx| {
			conversation.receive(0, Body::Text(text.into()), cx);
			let id = conversation.id();
			let notification = i32::try_from(id.0).expect("the app has a handful of conversations");
			let link = link(id);
			cx.call_host(
				&PostNotification::new(notification, CHANNEL, conversation.title(), text)
					.with_link(link.as_str()),
			)
		});
		Ok(posted.await?)
	})
}
