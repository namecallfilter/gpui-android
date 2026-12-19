//! Android intents and host-bridge fixture exercising runtime permissions, media and file pickers,
//! persisted content access, sharing, and deep-link intent streams.
//!
//! The fixture's manifest declares `READ_CONTACTS` and registers the `gpui-intents` URI scheme.

use std::collections::BTreeMap;
use std::io::{self, Read as _};

use gpui::android::{
	AppExt, CheckPermissions, ContentInfo, ContentMode, HostCall, HostError, Intent, Intents,
	KeepContentAccess, KeptContent, MediaKind, PermissionStatus, PickFiles, PickMedia,
	QueryContent, ReleaseContentAccess, RequestPermissions, SafeAreaElement, Share,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Result, SharedString, Task, Window, WindowHandle, WindowOptions,
	black, div, img, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The permission that the app asks for.
pub const CONTACTS: &str = "android.permission.READ_CONTACTS";

/// The app's one screen.
pub struct Screen {
	contacts: SharedString,
	photos: Vec<String>,
	photos_line: SharedString,
	file: Option<String>,
	file_line: SharedString,
	read: SharedString,
	kept: SharedString,
	shared: SharedString,
	links: usize,
	link: SharedString,
}

impl Screen {
	fn new(cx: &mut Context<Self>) -> Self {
		let check = cx.call_host(&CheckPermissions {
			permissions: &[CONTACTS],
		});
		show(cx, check, Self::show_contacts);
		follow_links(cx);
		show(cx, cx.call_host(&KeptContent), |screen, kept| {
			if screen.file.is_none()
				&& let Ok([first, ..]) = kept.as_deref()
			{
				screen.file_line = format!("File: {first}").into();
				screen.file = Some(first.clone());
			}
			screen.show_kept(kept);
		});
		Self {
			contacts: "Contacts".into(),
			photos: Vec::new(),
			photos_line: "Photos: not picked".into(),
			file: None,
			file_line: "File: not picked".into(),
			read: "Read: nothing".into(),
			kept: "Kept files".into(),
			shared: "Nothing shared".into(),
			links: 0,
			link: "No link".into(),
		}
	}

	fn ask_for_contacts(cx: &mut Context<Self>) {
		let request = cx.call_host(&RequestPermissions {
			permissions: &[CONTACTS],
		});
		show(cx, request, Self::show_contacts);
	}

	fn show_contacts(&mut self, statuses: Result<BTreeMap<String, PermissionStatus>, HostError>) {
		self.contacts = match statuses.map(|statuses| statuses[CONTACTS]) {
			Ok(PermissionStatus::Granted) => "Contacts: granted".into(),
			Ok(PermissionStatus::ShowRationale) => "Contacts: denied, and to be explained".into(),
			Ok(PermissionStatus::Denied) => "Contacts: denied".into(),
			Err(error) => format!("Contacts: {error}").into(),
		};
	}

	fn pick_photos(cx: &mut Context<Self>) {
		let pick = cx.call_host(&PickMedia {
			kind: MediaKind::Images,
			limit: 3,
		});
		show(cx, pick, |screen, photos| match photos {
			Ok(photos) => {
				screen.photos_line = format!("Photos: {} picked", photos.len()).into();
				screen.photos = photos;
			}
			Err(error) => screen.photos_line = format!("Photos: {error}").into(),
		});
	}

	fn pick_file(cx: &mut Context<Self>) {
		let pick = cx.call_host(&PickFiles {
			mime_types: &["text/*", "application/pdf"],
			multiple: false,
		});
		show(cx, pick, |screen, files| {
			screen.file_line = match files.as_deref() {
				Ok([file, ..]) => {
					screen.file = Some(file.clone());
					format!("File: {file}").into()
				}
				Ok([]) => "File: none picked".into(),
				Err(error) => format!("File: {error}").into(),
			};
		});
	}

	fn read_file(&self, cx: &mut Context<Self>) {
		let Some(uri) = &self.file else {
			return;
		};
		let info = cx.call_host(&QueryContent { uri });
		let file = cx.open_content(uri);
		let bytes = cx.background_executor().spawn(async move {
			let mut bytes = Vec::new();
			file.await?.read_to_end(&mut bytes)?;
			io::Result::Ok(bytes)
		});
		cx.spawn(async move |screen, cx| {
			let read = describe(info.await, bytes.await);
			screen.update(cx, |screen, cx| {
				screen.read = read;
				cx.notify();
			})
		})
		.detach_and_log_err(cx);
	}

	fn keep_file(&self, cx: &mut Context<Self>) {
		if let Some(uri) = &self.file {
			let keep = cx.call_host(&KeepContentAccess {
				uri,
				mode: ContentMode::Read,
			});
			Self::show_kept_after(keep, cx);
		}
	}

	fn release_file(&self, cx: &mut Context<Self>) {
		if let Some(uri) = &self.file {
			let release = cx.call_host(&ReleaseContentAccess { uri });
			Self::show_kept_after(release, cx);
		}
	}

	fn show_kept_after(call: HostCall<()>, cx: &mut Context<Self>) {
		cx.spawn(async move |screen, cx| {
			let kept = match call.await {
				Ok(()) => cx.update(|cx| cx.call_host(&KeptContent)).await,
				Err(error) => Err(error),
			};
			screen.update(cx, |screen, cx| {
				screen.show_kept(kept);
				cx.notify();
			})
		})
		.detach_and_log_err(cx);
	}

	fn show_kept(&mut self, kept: Result<Vec<String>, HostError>) {
		self.kept = match kept {
			Ok(kept) => format!("Kept files: {}", kept.len()).into(),
			Err(error) => format!("Kept files: {error}").into(),
		};
	}

	fn share(&self, cx: &mut Context<Self>) {
		let uris: Vec<&str> = self.photos.iter().map(String::as_str).collect();
		let share = cx.call_host(&if uris.is_empty() {
			Share::text("Shared from gpui-android")
		} else {
			Share::files(&uris, "image/*")
		});
		show(cx, share, |screen, shared| {
			screen.shared = match shared {
				Ok(()) => "Share sheet opened".into(),
				Err(error) => format!("Share: {error}").into(),
			};
		});
	}
}

fn describe(info: Result<ContentInfo, HostError>, bytes: io::Result<Vec<u8>>) -> SharedString {
	let (info, bytes) = match (info, bytes) {
		(Ok(info), Ok(bytes)) => (info, bytes),
		(Err(error), _) => return format!("Read: {error}").into(),
		(_, Err(error)) => return format!("Read: {error}").into(),
	};
	let name = info.name.as_deref().unwrap_or("no name");
	let mime_type = info.mime_type.as_deref().unwrap_or("no type");
	let size = info
		.size
		.map_or_else(|| "no size".to_owned(), |size| format!("{size} bytes"));
	let text = String::from_utf8_lossy(&bytes);
	let first_line = text.lines().next().unwrap_or_default();
	format!("Read: {name}, {mime_type}, {size}: {first_line}").into()
}

fn show<T: 'static>(
	cx: &mut Context<Screen>, call: HostCall<T>,
	show: impl FnOnce(&mut Screen, Result<T, HostError>) + 'static,
) where
	HostCall<T>: Future<Output = Result<T, HostError>>,
{
	cx.spawn(async move |screen, cx| {
		let result = call.await;
		screen.update(cx, |screen, cx| {
			show(screen, result);
			cx.notify();
		})
	})
	.detach_and_log_err(cx);
}

fn follow_links(cx: &mut Context<Screen>) {
	let mut intents = cx.open_host_stream(&Intents);
	let followed: Task<Result<()>> = cx.spawn(async move |screen, cx| {
		while let Some(intent) = intents.next().await {
			let Some(link) = describe_intent(intent?) else {
				continue;
			};
			screen.update(cx, |screen, cx| {
				screen.links += 1;
				screen.link = format!("Link {}: {link}", screen.links).into();
				cx.notify();
			})?;
		}
		Ok(())
	});
	followed.detach_and_log_err(cx);
}

/// The link that `intent` opens, or the type, files and extras of what it shares.
fn describe_intent(intent: Intent) -> Option<String> {
	if let Some(link) = intent.data {
		return Some(link);
	}
	let mime_type = intent.mime_type?;
	let extras = intent
		.extras
		.iter()
		.map(|(name, value)| format!("{name}={value}"));
	let described: Vec<String> = [mime_type, intent.clip_uris.join(" ")]
		.into_iter()
		.chain(extras)
		.collect();
	Some(described.join(", "))
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let photos = self
			.photos
			.iter()
			.map(|photo| img(photo.clone()).size(px(64.)));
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
			.child(self.contacts.clone())
			.child(button(cx, "Ask for contacts", |_, cx| {
				Self::ask_for_contacts(cx);
			}))
			.child(self.photos_line.clone())
			.child(button(cx, "Pick photos", |_, cx| Self::pick_photos(cx)))
			.child(self.file_line.clone())
			.child(button(cx, "Pick a file", |_, cx| Self::pick_file(cx)))
			.child(self.read.clone())
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(button(cx, "Read it", Self::read_file))
					.child(button(cx, "Keep it", Self::keep_file))
					.child(button(cx, "Let go of it", Self::release_file)),
			)
			.child(self.kept.clone())
			.child(self.shared.clone())
			.child(button(cx, "Share", Self::share))
			.child(div().flex().gap_x(px(8.)).children(photos))
	}
}

fn button(
	cx: &mut Context<Screen>, label: &'static str, click: fn(&Screen, &mut Context<Screen>),
) -> impl IntoElement + use<> {
	div()
		.id(label)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(cx.listener(move |screen: &mut Screen, _: &ClickEvent, _, cx| click(screen, cx)))
}

/// Opens the app's window, which shows whether the app can read the contacts and follows links.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Screen::new))
}
