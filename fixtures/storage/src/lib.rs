//! A gpui-android app that stores what it has to keep: it shows its directories, writes a note to its
//! preferences, which its Android code could read too, and keeps a secret that Android's Keystore
//! encrypts.

use std::path::Path;

use gpui::android::{
	AppDirs, AppExt, Dirs, HostError, ReadPreference, ReadSecret, SafeAreaElement, WritePreference,
	WriteSecret,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Result, SharedString, Window, WindowHandle, WindowOptions, black,
	div, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The preference that the note is stored as.
pub const NOTE: &str = "note";
/// The secret that the token is stored as.
pub const TOKEN: &str = "token";

/// The app's one screen.
pub struct Screen {
	dirs: Vec<SharedString>,
	note: SharedString,
	secret: SharedString,
	saved: u32,
}

impl Screen {
	fn new(cx: &mut Context<Self>) -> Self {
		show(cx, cx.call_host(&AppDirs), |screen, dirs| {
			screen.dirs = match dirs {
				Ok(dirs) => lines(&dirs),
				Err(error) => vec![format!("Directories: {error}").into()],
			};
		});
		Self::read_note(cx);
		Self::read_secret(cx);
		Self {
			dirs: Vec::new(),
			note: "Note".into(),
			secret: "Secret".into(),
			saved: 0,
		}
	}

	fn save_note(&mut self, cx: &mut Context<Self>) {
		self.saved += 1;
		let note = format!("Note {}", self.saved);
		let write = cx.call_host(&WritePreference {
			key: NOTE,
			value: Some(&note),
		});
		// The host reads after it has written, as it runs the calls in the order they were made.
		let read = cx.call_host(&ReadPreference { key: NOTE });
		show(
			cx,
			async move { write.await.and(read.await) },
			Self::show_note,
		);
	}

	fn read_note(cx: &mut Context<Self>) {
		let read = cx.call_host(&ReadPreference { key: NOTE });
		show(cx, read, Self::show_note);
	}

	fn show_note(&mut self, note: Result<Option<String>, HostError>) {
		self.note = line("Note", note);
	}

	fn save_secret(&mut self, cx: &mut Context<Self>) {
		self.saved += 1;
		let token = format!("Token {}", self.saved);
		let write = cx.call_host(&WriteSecret {
			key: TOKEN,
			value: Some(&token),
		});
		let read = cx.call_host(&ReadSecret { key: TOKEN });
		show(
			cx,
			async move { write.await.and(read.await) },
			Self::show_secret,
		);
	}

	fn forget_secret(cx: &mut Context<Self>) {
		let write = cx.call_host(&WriteSecret {
			key: TOKEN,
			value: None,
		});
		let read = cx.call_host(&ReadSecret { key: TOKEN });
		show(
			cx,
			async move { write.await.and(read.await) },
			Self::show_secret,
		);
	}

	fn read_secret(cx: &mut Context<Self>) {
		let read = cx.call_host(&ReadSecret { key: TOKEN });
		show(cx, read, Self::show_secret);
	}

	fn show_secret(&mut self, secret: Result<Option<String>, HostError>) {
		self.secret = line("Secret", secret);
	}
}

fn lines(dirs: &Dirs) -> Vec<SharedString> {
	let shown = |name: &str, dir: Option<&Path>| -> SharedString {
		match dir {
			Some(dir) => format!("{name}: {}", dir.display()).into(),
			None => format!("{name}: none").into(),
		}
	};
	vec![
		shown("Files", Some(&dirs.files)),
		shown("Cache", Some(&dirs.cache)),
		shown("No backup", Some(&dirs.no_backup)),
		shown("External files", dirs.external_files.as_deref()),
		shown("External cache", dirs.external_cache.as_deref()),
	]
}

fn line(name: &str, value: Result<Option<String>, HostError>) -> SharedString {
	match value {
		Ok(Some(value)) => format!("{name}: {value}").into(),
		Ok(None) => format!("{name}: none").into(),
		Err(error) => format!("{name}: {error}").into(),
	}
}

fn show<T: 'static>(
	cx: &mut Context<Screen>, call: impl Future<Output = Result<T, HostError>> + 'static,
	show: impl FnOnce(&mut Screen, Result<T, HostError>) + 'static,
) {
	cx.spawn(async move |screen, cx| {
		let result = call.await;
		screen.update(cx, |screen, cx| {
			show(screen, result);
			cx.notify();
		})
	})
	.detach_and_log_err(cx);
}

impl Render for Screen {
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
			.children(self.dirs.iter().cloned())
			.child(self.note.clone())
			.child(button(cx, "Save a note", Self::save_note))
			.child(button(cx, "Read the note", |_, cx| Self::read_note(cx)))
			.child(self.secret.clone())
			.child(button(cx, "Save a secret", Self::save_secret))
			.child(button(cx, "Forget the secret", |_, cx| {
				Self::forget_secret(cx);
			}))
	}
}

fn button(
	cx: &mut Context<Screen>, label: &'static str, click: fn(&mut Screen, &mut Context<Screen>),
) -> impl IntoElement + use<> {
	div()
		.id(label)
		.p(px(12.))
		.bg(rgb(0x58_65f2))
		.text_color(white())
		.child(label)
		.on_click(cx.listener(move |screen: &mut Screen, _: &ClickEvent, _, cx| click(screen, cx)))
}

/// Opens the app's window, which shows the app's directories, its note and its secret.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Screen>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Screen::new))
}
