//! Material 3 Expressive sleep, steps, and spending tracker with animated goal rings, scrubbable
//! trend charts, a four-step entry form, autofill and Credential Manager passkeys, and full
//! process-death state restoration.

mod badge;
mod charts;
mod dashboard;
mod day;
mod draft;
mod entry_form;
mod field;
mod journal;
mod metric;
mod profile;

use anyhow::ensure;
use gpui::components::{
	ExtendedFloatingActionButton, IconButton, NavigationSuite, NavigationSuiteItem, Scaffold,
	SnackbarHost, SnackbarHostState, SnackbarVisuals, Theme, TopAppBar, TopAppBarScroll,
	TypeStyleExt,
};
use gpui::material_symbols::{
	ACCOUNT_CIRCLE, ADD, ADD_CIRCLE, CLOSE, HOME, MaterialSymbols, REFRESH,
};
use gpui::native::{AppExt, RestoredState, SaveState, SystemBarIcons, WindowExt};
use gpui::prelude::*;
use gpui::{
	App, Application, Entity, ReadGlobal, Result, ScrollHandle, SharedString, Subscription, Task,
	Window, WindowAppearance, WindowHandle, WindowOptions, div,
};
use serde::{Deserialize, Serialize};

use crate::dashboard::Dashboard;
use crate::day::Day;
use crate::draft::Draft;
use crate::entry_form::{EntryForm, Logged};
use crate::journal::{Entry, Goals, Journal, Period};
use crate::metric::Metric;
use crate::profile::Profile;

#[gpui::native::main]
fn main() {
	Application::new().with_assets(MaterialSymbols).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// A tab of the app's navigation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
	#[default]
	Dashboard,
	Log,
	Profile,
}

/// The app's window: the dashboard, the entry form and the profile, a tab each.
pub struct Tracker {
	tab: Tab,
	journal: Entity<Journal>,
	dashboard: Entity<Dashboard>,
	form: Entity<EntryForm>,
	profile: Entity<Profile>,
	bars: [Entity<TopAppBarScroll>; 3],
	snackbars: Entity<SnackbarHostState>,
	// Last JSON sent to Android, or None until restoration finishes (avoids clobbering saved state).
	saved: Option<String>,
	_restoring: Task<Result<()>>,
	_changes: [Subscription; 5],
}

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
	tab: Tab,
	period: Period,
	metric: Metric,
	draft: Draft,
	name: String,
	email: String,
	goals: Goals,
	logged: Vec<Entry>,
}

impl Tracker {
	fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
		let today = Day(window.host_calendar().today);
		let journal = cx.new(|_| Journal::sample(today));
		let [dashboard_scroll, form_scroll, profile_scroll] = [(); 3].map(|()| ScrollHandle::new());
		let bars = [&dashboard_scroll, &form_scroll, &profile_scroll]
			.map(|scroll| cx.new(|cx| TopAppBarScroll::pinned(scroll, cx)));
		let dashboard = cx.new(|cx| Dashboard::new(journal.clone(), dashboard_scroll, cx));
		let form = cx.new(|cx| EntryForm::new(journal.clone(), form_scroll, cx));
		let profile = cx.new(|cx| Profile::new(journal.clone(), profile_scroll, cx));
		Self {
			_changes: [
				cx.observe(&journal, |tracker, _, cx| tracker.save(cx)),
				cx.observe(&dashboard, |tracker, _, cx| tracker.save(cx)),
				cx.observe(&form, |tracker, _, cx| tracker.save(cx)),
				cx.observe(&profile, |tracker, _, cx| tracker.save(cx)),
				cx.subscribe(&form, |tracker, _, Logged(entry), cx| {
					tracker.logged(entry.clone(), cx);
				}),
			],
			_restoring: restore(cx),
			tab: Tab::Dashboard,
			journal,
			dashboard,
			form,
			profile,
			bars,
			snackbars: cx.new(|_| SnackbarHostState::default()),
			saved: None,
		}
	}

	fn select(&mut self, tab: Tab, cx: &mut Context<Self>) {
		self.tab = tab;
		self.save(cx);
		cx.notify();
	}

	fn logged(&mut self, entry: Entry, cx: &mut Context<Self>) {
		let message = format!(
			"Logged {}",
			entry.metric.logged(entry.amount, entry.category)
		);
		let metric = entry.metric;
		self.journal
			.update(cx, |journal, cx| journal.log(entry, cx));
		self.dashboard
			.update(cx, |dashboard, cx| dashboard.show(metric, cx));
		self.select(Tab::Dashboard, cx);
		self.snackbar(message, cx);
	}

	fn snackbar(&self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
		let visuals = SnackbarVisuals::new(message);
		self.snackbars
			.update(cx, |snackbars, cx| snackbars.show(visuals, cx))
			.detach();
	}

	fn state(&self, cx: &App) -> Saved {
		let dashboard = self.dashboard.read(cx);
		let journal = self.journal.read(cx);
		let (name, email) = self.profile.read(cx).account(cx);
		Saved {
			tab: self.tab,
			period: dashboard.period(),
			metric: dashboard.metric(),
			draft: self.form.read(cx).draft(cx),
			name,
			email,
			goals: journal.goals(),
			logged: journal.logged().to_vec(),
		}
	}

	fn save(&mut self, cx: &mut Context<Self>) {
		let Some(saved) = &self.saved else {
			return;
		};
		let state = serde_json::to_string(&self.state(cx)).expect("the state is written as JSON");
		if *saved != state {
			let save = cx.call_host(&SaveState {
				state: Some(&state),
			});
			cx.foreground_executor().spawn(save).detach_and_log_err(cx);
			self.saved = Some(state);
		}
	}

	fn restore(&mut self, state: &str, cx: &mut Context<Self>) -> Result<()> {
		let saved: Saved = serde_json::from_str(state)?;
		ensure!(
			saved.logged.iter().all(Entry::is_valid),
			"a kept entry isn't one that the app logs"
		);
		ensure!(
			saved
				.draft
				.metric
				.is_none_or(|metric| saved.draft.category < metric.categories().len()),
			"the kept draft's category isn't one of its metric's"
		);
		self.tab = saved.tab;
		self.dashboard.update(cx, |dashboard, cx| {
			dashboard.restore(saved.period, saved.metric, cx);
		});
		self.form
			.update(cx, |form, cx| form.restore(saved.draft, cx));
		self.profile.update(cx, |profile, cx| {
			profile.restore(saved.name, saved.email, cx);
		});
		self.journal.update(cx, |journal, cx| {
			journal.restore(saved.goals, saved.logged, cx);
		});
		cx.notify();
		Ok(())
	}

	fn top_bar(&self, window: &Window, cx: &Context<Self>) -> TopAppBar {
		let bar = &self.bars[self.tab as usize];
		match self.tab {
			Tab::Dashboard => {
				let calendar = window.host_calendar();
				let today = Day(calendar.today);
				TopAppBar::small("Today")
					.subtitle(today.long(calendar))
					.scroll(bar)
			}
			Tab::Log => TopAppBar::small("New entry").scroll(bar).action(
				IconButton::standard("start-over", "Start over", REFRESH.svg()).on_click(
					cx.listener(|tracker, _, _, cx| {
						tracker.form.update(cx, EntryForm::reset);
					}),
				),
			),
			Tab::Profile => TopAppBar::small("Profile").scroll(bar),
		}
	}
}

impl Render for Tracker {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		follow_appearance(window);
		// The host tells the window what day it is only after the window opens, and again when the
		// date changes, and a render is all that follows either.
		let today = Day(window.host_calendar().today);
		self.journal
			.update(cx, |journal, cx| journal.set_today(today, cx));
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let tab = |tab: Tab, id: &'static str, label: &'static str, icon| {
			NavigationSuiteItem::new(id, label, icon, self.tab == tab)
				.on_click(cx.listener(move |tracker, _, _, cx| tracker.select(tab, cx)))
		};
		let navigation = NavigationSuite::new("tabs").items([
			tab(Tab::Dashboard, "dashboard-tab", "Dashboard", HOME.svg()),
			tab(Tab::Log, "log-tab", "Log", ADD_CIRCLE.svg()),
			tab(Tab::Profile, "profile-tab", "Profile", ACCOUNT_CIRCLE.svg()),
		]);
		let content = match self.tab {
			Tab::Dashboard => self.dashboard.clone().into_any_element(),
			Tab::Log => self.form.clone().into_any_element(),
			Tab::Profile => self.profile.clone().into_any_element(),
		};
		div()
			.size_full()
			.bg(scheme.surface)
			.text_color(scheme.on_surface)
			.child(
				Scaffold::new()
					.type_style(theme.typography.body_large)
					.top_bar(self.top_bar(window, cx))
					.navigation(navigation)
					.when(self.tab == Tab::Dashboard, |scaffold| {
						scaffold.floating_action_button(
							ExtendedFloatingActionButton::new("log-entry", "Log entry", ADD.svg())
								.on_click(
									cx.listener(|tracker, _, _, cx| tracker.select(Tab::Log, cx)),
								),
						)
					})
					.snackbar_host(SnackbarHost::new(
						"snackbars",
						self.snackbars.clone(),
						CLOSE.svg(),
					))
					.child(content),
			)
	}
}

fn restore(cx: &mut Context<Tracker>) -> Task<Result<()>> {
	let restored = cx.call_host(&RestoredState);
	cx.spawn(async move |tracker, cx| {
		let state = restored.await?;
		tracker.update(cx, |tracker, cx| {
			let message = match state.map(|state| tracker.restore(&state, cx)) {
				Some(Ok(())) => Some("Picked up where you left off"),
				Some(Err(_)) => Some("Couldn't pick up where you left off"),
				None => None,
			};
			tracker.saved = Some(String::new());
			tracker.save(cx);
			if let Some(message) = message {
				tracker.snackbar(message, cx);
			}
		})
	})
}

fn follow_appearance(window: &mut Window) {
	let icons = match window.appearance() {
		WindowAppearance::Light | WindowAppearance::VibrantLight => SystemBarIcons::Dark,
		WindowAppearance::Dark | WindowAppearance::VibrantDark => SystemBarIcons::Light,
	};
	window.set_status_bar_icons(icons);
	window.set_navigation_bar_icons(icons);
}

/// Gives the app Material's theme with the system's colors, and opens its window on the dashboard,
/// or as Android kept it.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Tracker>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |window, cx| {
		cx.new(|cx| Tracker::new(window, cx))
	})
}
