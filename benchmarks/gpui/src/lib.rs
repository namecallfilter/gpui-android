//! Benchmark app matching `benchmarks/compose` for `benchmarks/macrobenchmark`.
//!
//! `bench://news` opens the feed, `bench://chat` the chat, and any other intent the greeting.

mod avatar;
mod chat;
mod content;
mod hello;
mod news;
mod picture;
#[cfg(test)]
mod tests;

use gpui::android::{AppExt, HostMethod, Intents, SystemBarIcons, WindowExt};
use gpui::components::{ColorScheme, Colors, Theme};
use gpui::material_symbols::MaterialSymbols;
use gpui::prelude::*;
use gpui::{
	AnyView, App, Application, Entity, Result, Subscription, Task, WeakEntity, Window,
	WindowAppearance, WindowOptions,
};
use serde::Serialize;

use crate::chat::Chat;
use crate::hello::Hello;
use crate::news::News;

#[gpui::android::main]
fn main() {
	Application::new()
		.with_assets(MaterialSymbols)
		.run(follow_intents);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
	Hello,
	News,
	Chat,
}

impl Screen {
	fn of_link(link: Option<&str>) -> Self {
		match link {
			Some("bench://news") => Self::News,
			Some("bench://chat") => Self::Chat,
			_ => Self::Hello,
		}
	}
}

enum Shown {
	Hello(Entity<Hello>),
	News {
		news: Entity<News>,
		_loaded: Subscription,
	},
	Chat(Entity<Chat>),
}

struct Bench {
	screen: Screen,
	shown: Shown,
	reporting: bool,
	_appearance: Subscription,
}

impl Bench {
	fn new(screen: Screen, window: &mut Window, cx: &mut Context<Self>) -> Self {
		follow_appearance(window);
		let mut bench = Self {
			screen,
			shown: Self::make(screen, cx),
			reporting: true,
			_appearance: cx.observe_window_appearance(window, |_, window, _| {
				follow_appearance(window);
			}),
		};
		bench.report_if_drawn(cx);
		bench
	}

	fn make(screen: Screen, cx: &mut Context<Self>) -> Shown {
		match screen {
			Screen::Hello => Shown::Hello(cx.new(|_| Hello::default())),
			Screen::News => {
				let news = cx.new(News::new);
				let loaded = cx.observe(&news, |bench, _, cx| bench.report_if_drawn(cx));
				Shown::News {
					news,
					_loaded: loaded,
				}
			}
			Screen::Chat => Shown::Chat(cx.new(Chat::new)),
		}
	}

	fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
		if screen != self.screen {
			self.screen = screen;
			self.shown = Self::make(screen, cx);
			cx.notify();
		}
		self.reporting = true;
		self.report_if_drawn(cx);
	}

	fn report_if_drawn(&mut self, cx: &mut Context<Self>) {
		let drawn = match &self.shown {
			Shown::Hello(_) | Shown::Chat(_) => true,
			Shown::News { news, .. } => news.read(cx).has_loaded(),
		};
		if !(self.reporting && drawn) {
			return;
		}
		self.reporting = false;
		// Spawn separately so the host receives the report after the batch that draws the content.
		let report = cx.call_host(&ReportFullyDrawn);
		cx.foreground_executor()
			.spawn(report)
			.detach_and_log_err(cx);
	}
}

impl Render for Bench {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let view: AnyView = match &self.shown {
			Shown::Hello(hello) => hello.clone().into(),
			Shown::News { news, .. } => news.clone().into(),
			Shown::Chat(chat) => chat.clone().into(),
		};
		view
	}
}

#[derive(Debug, Serialize)]
struct ReportFullyDrawn;

impl HostMethod for ReportFullyDrawn {
	type Output = ();

	const NAME: &'static str = "bench.report_fully_drawn";
}

fn follow_intents(cx: &mut App) {
	let mut intents = cx.open_host_stream(&Intents);
	let follow: Task<Result<()>> = cx.spawn(async move |cx| {
		let mut bench: Option<WeakEntity<Bench>> = None;
		while let Some(intent) = intents.next().await {
			let screen = Screen::of_link(intent?.data.as_deref());
			match &bench {
				Some(bench) => bench.update(cx, |bench, cx| bench.show(screen, cx))?,
				None => bench = Some(cx.update(|cx| open(screen, cx))?.downgrade()),
			}
		}
		Ok(())
	});
	follow.detach_and_log_err(cx);
}

fn follow_appearance(window: &mut Window) {
	let icons = match window.appearance() {
		WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
		WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
	};
	window.set_status_bar_icons(icons);
	window.set_navigation_bar_icons(icons);
}

// Use baseline colors rather than dynamic system colors so gpui-android and Compose match across all Android versions.
fn open(screen: Screen, cx: &mut App) -> Result<Entity<Bench>> {
	let colors = Colors::custom(ColorScheme::expressive_light(), ColorScheme::dark());
	Theme::set(
		Theme {
			colors,
			..Theme::default()
		},
		cx,
	);
	let mut opened = None;
	cx.open_window(WindowOptions::default(), |window, cx| {
		let bench = cx.new(|cx| Bench::new(screen, window, cx));
		opened = Some(bench.clone());
		bench
	})?;
	Ok(opened.expect("a window that opened was given its root"))
}
