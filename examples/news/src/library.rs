use std::collections::HashSet;

use gpui::android::{AppExt, ReadPreference, WritePreference};
use gpui::{Context, EventEmitter, TaskExt as _};

use crate::article::{self, Article};

/// The preference that holds the saved stories' slugs, one per line, the last saved first.
pub const SAVED: &str = "saved";

pub struct Library {
	saved: Vec<&'static Article>,
	read: HashSet<&'static str>,
}

/// A change to the saved stories that the app tells the user of.
#[derive(Debug, Clone, Copy)]
pub enum LibraryEvent {
	Saved,
	Removed(&'static Article),
}

impl EventEmitter<LibraryEvent> for Library {}

impl Library {
	/// A library with nothing saved, which reads the stories saved before from the preferences.
	pub fn new(cx: &mut Context<Self>) -> Self {
		let stored = cx.call_host(&ReadPreference { key: SAVED });
		cx.spawn(async move |library, cx| {
			let stored = stored.await?;
			library.update(cx, |library, cx| {
				library.restore(stored.as_deref().unwrap_or_default());
				cx.notify();
			})
		})
		.detach_and_log_err(cx);
		Self {
			saved: Vec::new(),
			read: HashSet::new(),
		}
	}

	fn restore(&mut self, stored: &str) {
		for article in stored.lines().filter_map(article::find) {
			if !self.is_saved(article) {
				self.saved.push(article);
			}
		}
	}

	pub fn saved(&self) -> &[&'static Article] {
		&self.saved
	}

	pub fn is_saved(&self, article: &Article) -> bool {
		self.saved.iter().any(|saved| saved.slug == article.slug)
	}

	pub fn is_read(&self, article: &Article) -> bool {
		self.read.contains(article.slug)
	}

	pub fn mark_read(&mut self, article: &'static Article, cx: &mut Context<Self>) {
		if self.read.insert(article.slug) {
			cx.notify();
		}
	}

	/// Saves `article`, or takes it out of the saved stories if it is saved, and writes the saved
	/// stories to the preferences.
	pub fn toggle_saved(&mut self, article: &'static Article, cx: &mut Context<Self>) {
		let event = if let Some(at) = self
			.saved
			.iter()
			.position(|saved| saved.slug == article.slug)
		{
			self.saved.remove(at);
			LibraryEvent::Removed(article)
		} else {
			self.saved.insert(0, article);
			LibraryEvent::Saved
		};
		let stored: Vec<&str> = self.saved.iter().map(|saved| saved.slug).collect();
		let write = cx.call_host(&WritePreference {
			key: SAVED,
			value: Some(&stored.join("\n")),
		});
		cx.spawn(async move |_, _| write.await)
			.detach_and_log_err(cx);
		cx.emit(event);
		cx.notify();
	}
}
