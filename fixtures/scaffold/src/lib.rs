//! Exercises Material 3 `Scaffold`, `TopAppBar`, adaptive `NavigationSuite`,
//! `FloatingActionButton`, `SnackbarHost`, `ListDetailPaneScaffold`, `TabPager`,
//! `SwipeToDismissBox`, and `WindowSizeClass` in a sample mailbox screen.

use gpui::android::{Bound, DrivenElement};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Entity, ReadGlobal, Result, SharedString, Stateful, Window,
	WindowHandle, WindowOptions, div, px,
};
use gpui_android_components::material_symbols::{CLOSE, EDIT, INFO, MAIL, MaterialSymbols};
use gpui_android_components::{
	Button, FloatingActionButton, ListDetailPaneScaffold, ListItem, NavigationSuite,
	NavigationSuiteItem, PagerState, Scaffold, SizeClass, SnackbarHost, SnackbarHostState,
	SnackbarVisuals, SwipeToDismissBox, SwipeToDismissBoxState, SwipeToDismissBoxValue, Tab,
	TabPager, Theme, TopAppBar, TypeStyleExt, WindowSizeClass,
};

/// How many messages the inbox has at first.
pub const MESSAGES: usize = 8;

#[gpui::android::main]
fn main() {
	Application::new().with_assets(MaterialSymbols).run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination {
	Mail,
	Layout,
}

/// The app's one screen.
#[derive(Debug)]
pub struct Mailbox {
	destination: Destination,
	pager: Entity<PagerState>,
	inbox: Vec<(usize, Entity<SwipeToDismissBoxState>)>,
	archived: Vec<usize>,
	opened: Option<usize>,
	next: usize,
	snackbars: Entity<SnackbarHostState>,
}

impl Mailbox {
	fn new(cx: &mut Context<Self>) -> Self {
		let mut mailbox = Self {
			destination: Destination::Mail,
			pager: cx.new(|cx| PagerState::new(0, cx)),
			inbox: Vec::new(),
			archived: Vec::new(),
			opened: None,
			next: 1,
			snackbars: cx.new(|_| SnackbarHostState::default()),
		};
		mailbox.reset(cx);
		mailbox
	}

	fn reset(&mut self, cx: &mut Context<Self>) {
		self.inbox = (1..=MESSAGES)
			.map(|message| row_state(message, cx))
			.collect();
		self.archived.clear();
		self.opened = None;
		self.next = MESSAGES + 1;
		self.pager
			.update(cx, |pager, cx| pager.scroll_to_page(0, cx));
		cx.notify();
	}

	fn dismissed(
		&mut self, message: usize, direction: SwipeToDismissBoxValue, cx: &mut Context<Self>,
	) {
		self.inbox.retain(|(kept, _)| *kept != message);
		if direction == SwipeToDismissBoxValue::StartToEnd {
			self.archived.push(message);
		}
		if self.opened == Some(message) {
			self.opened = None;
		}
		cx.notify();
	}

	fn receive(&mut self, cx: &mut Context<Self>) {
		let message = self.next;
		self.next += 1;
		self.inbox.insert(0, row_state(message, cx));
		let visuals = SnackbarVisuals::new(format!("Message {message} came in"));
		self.snackbars
			.update(cx, |snackbars, cx| snackbars.show(visuals, cx))
			.detach();
		cx.notify();
	}

	fn mail(&self, window: &Window, cx: &Context<Self>) -> ListDetailPaneScaffold {
		let theme = Theme::global(cx);
		let rows = self
			.inbox
			.iter()
			.map(|(message, state)| self.row(*message, state, window, cx));
		let archived = self
			.archived
			.iter()
			.map(|message| ListItem::new(("archived", *message), format!("Message {message}")));
		let reset = Button::text("reset", "Reset")
			.on_click(cx.listener(|mailbox, _, _, cx| mailbox.reset(cx)));
		let list = div()
			.flex()
			.flex_col()
			.size_full()
			.child(
				div()
					.flex()
					.items_center()
					.justify_between()
					.px(px(16.))
					.child(format!(
						"{} in the inbox, {} archived",
						self.inbox.len(),
						self.archived.len()
					))
					.child(reset),
			)
			.child(
				TabPager::primary("pager", &self.pager)
					.flex_1()
					.min_h(px(0.))
					.tabs([
						Tab::new("inbox", "Inbox"),
						Tab::new("archived", "Archived"),
						Tab::new("about", "About"),
					])
					.child(page("inbox-page").children(rows))
					.child(
						page("archived-page")
							.children(archived)
							.when(self.archived.is_empty(), |page| {
								page.p(px(16.)).child("Nothing is archived.")
							}),
					)
					.child(page("about-page").p(px(16.)).child(SharedString::from(
						"Swipe along the pages, or click a tab, to go through them.",
					))),
			);
		let detail = self.opened.map(|message| {
			div()
				.flex()
				.flex_col()
				.gap(px(8.))
				.p(px(16.))
				.child(
					div()
						.type_style(theme.typography.headline_small)
						.child(format!("Message {message}")),
				)
				.child(format!("This is message {message}."))
		});
		ListDetailPaneScaffold::new(list)
			.when_some(detail, ListDetailPaneScaffold::detail)
			.on_back(cx.listener(|mailbox, _, _, cx| {
				mailbox.opened = None;
				cx.notify();
			}))
	}

	fn row(
		&self, message: usize, state: &Entity<SwipeToDismissBoxState>, window: &Window,
		cx: &Context<Self>,
	) -> SwipeToDismissBox {
		let scheme = Theme::global(cx).colors.scheme(window);
		let offset = state.read(cx).offset();
		// Each side's background shows only while the row is moved off that side.
		let archive = div()
			.absolute()
			.inset_0()
			.flex()
			.items_center()
			.px(px(16.))
			.bg(scheme.secondary_container)
			.text_color(scheme.on_secondary_container)
			.bind(offset, Bound::opacity([(0., 0.), (0.01, 1.)]))
			.child("Archive");
		let delete = div()
			.absolute()
			.inset_0()
			.flex()
			.items_center()
			.justify_end()
			.px(px(16.))
			.bg(scheme.error_container)
			.text_color(scheme.on_error_container)
			.bind(offset, Bound::opacity([(-0.01, 1.), (0., 0.)]))
			.child("Delete");
		SwipeToDismissBox::new(("message", message), state)
			.background_content(div().relative().flex_1().child(archive).child(delete))
			.on_dismiss(cx.listener(move |mailbox, direction, _, cx| {
				mailbox.dismissed(message, *direction, cx);
			}))
			.child(
				ListItem::selectable(
					("item", message),
					format!("Message {message}"),
					self.opened == Some(message),
				)
				.supporting("Swipe right to archive, left to delete")
				.on_click(cx.listener(move |mailbox, _, _, cx| {
					mailbox.opened = Some(message);
					cx.notify();
				})),
			)
	}
}

impl Render for Mailbox {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = Theme::global(cx);
		let item = |id: &'static str, label: &'static str, icon, destination| {
			NavigationSuiteItem::new(id, label, icon, self.destination == destination).on_click(
				cx.listener(move |mailbox, _, _, cx| {
					mailbox.destination = destination;
					cx.notify();
				}),
			)
		};
		let navigation = NavigationSuite::new("destinations").items([
			item("mail", "Mail", MAIL.svg(), Destination::Mail),
			item("layout", "Layout", INFO.svg(), Destination::Layout),
		]);
		let (title, content) = match self.destination {
			Destination::Mail => ("Mailbox", self.mail(window, cx).into_any_element()),
			Destination::Layout => ("Window size", layout(window).into_any_element()),
		};
		Scaffold::new()
			.type_style(theme.typography.body_large)
			.top_bar(TopAppBar::small(title))
			.navigation(navigation)
			.floating_action_button(
				FloatingActionButton::new("receive", "New message", EDIT.svg())
					.on_click(cx.listener(|mailbox, _, _, cx| mailbox.receive(cx))),
			)
			.snackbar_host(SnackbarHost::new(
				"snackbars",
				self.snackbars.clone(),
				CLOSE.svg(),
			))
			.child(content)
	}
}

fn row_state(message: usize, cx: &mut Context<Mailbox>) -> (usize, Entity<SwipeToDismissBoxState>) {
	let row = cx.new(|cx| SwipeToDismissBoxState::new(SwipeToDismissBoxValue::Settled, cx));
	(message, row)
}

fn layout(window: &Window) -> Div {
	let class = WindowSizeClass::of(window);
	let name = |class| match class {
		SizeClass::Compact => "compact",
		SizeClass::Medium => "medium",
		SizeClass::Expanded => "expanded",
	};
	div().p(px(16.)).child(format!(
		"This window is {} wide and {} tall.",
		name(class.width),
		name(class.height)
	))
}

fn page(id: &'static str) -> Stateful<Div> {
	div().id(id).size_full().overflow_y_scroll()
}

/// Opens the app's window.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Mailbox>> {
	Theme::set(Theme::default(), cx);
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Mailbox::new))
}
