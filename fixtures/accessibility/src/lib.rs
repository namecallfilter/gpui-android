//! Exercises accessibility semantics: roles (heading, tab, checkbox, slider, progress indicator,
//! button), checked/selected/expanded states, range, dismiss and custom actions, labels, errors,
//! state descriptions, role descriptions, live regions, pane titles, hidden and merged elements,
//! traversal order, collections, and announcements.

use std::ops::RangeInclusive;

use gpui::android::{
	Accessibility, AccessibleElement, CollectionInfo, CollectionItemInfo, CustomAction,
	DismissAction, InputType, LiveRegion, RangeAction, Role, SafeAreaElement, TextInputState,
	Toggled, WindowExt, text_input,
};
use gpui::prelude::*;
use gpui::{
	App, Application, ClickEvent, Div, Entity, Result, SharedString, Stateful, Window,
	WindowHandle, WindowOptions, div, px, relative, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const VOLUMES: RangeInclusive<f32> = 0.0..=100.0;
const VOLUME_STEP: f32 = 5.;
const TEXT_SIZES: RangeInclusive<f32> = 12.0..=24.0;
const NAME_LIMIT: usize = 20;
const TEXT_SIZE_STEP: f32 = 1.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
	General,
	Privacy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Advanced {
	Collapsed,
	Expanded { tip: bool },
}

/// The app's one screen.
#[derive(Debug)]
pub struct Settings {
	remember: bool,
	notifications: [bool; 2],
	volume: f32,
	text_size: f32,
	size_slider: bool,
	imperial: bool,
	page: Page,
	advanced: Advanced,
	status: SharedString,
	name: Name,
}

#[derive(Debug)]
struct Name {
	state: Entity<TextInputState>,
	required: bool,
	hidden: bool,
	labelled: bool,
}

impl Render for Settings {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let toggle_remember = cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
			settings.remember = !settings.remember;
			let remember = if settings.remember { "on" } else { "off" };
			settings.status = format!("Remember me {remember}").into();
			cx.notify();
		});

		let remember = button("remember", "Remember me")
			.when(self.remember, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(self.remember))
			.on_click(toggle_remember);
		let delete = div()
			.p_4()
			.text_color(rgb(0x80_8080))
			.accessibility(|a| a.role(Role::Button).expanded(false).disabled(true))
			.child("Delete account");
		div()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(rgb(0x1e_1f22))
			.text_color(white())
			.child(
				div()
					.pb_4()
					.text_xl()
					.accessibility(|a| a.role(Role::Heading))
					.child("Settings"),
			)
			.child(
				div()
					.flex()
					.gap_2()
					.child(self.tab("general", "General", Page::General, cx))
					.child(self.tab("privacy", "Privacy", Page::Privacy, cx)),
			)
			.child(remember)
			.child(self.notifications(cx))
			.child(self.volume(cx))
			.child(self.sample(cx))
			.child(
				div()
					.flex()
					.gap_2()
					.child(self.unit("metric", "Metric", false, cx))
					.child(self.unit("imperial", "Imperial", true, cx))
					.child(self.size_slider(cx)),
			)
			.child(
				div()
					.p_4()
					.accessibility(|a| a.state_description("Almost full"))
					.child("Storage"),
			)
			.child(self.advanced(cx))
			.child(
				div()
					.flex()
					.gap_2()
					.child(delete)
					.child(self.edit_name(window, cx))
					.child(self.label_name(cx)),
			)
			.child(self.name(cx))
			.child(
				div()
					.flex()
					.gap_2()
					.child(backup())
					.child(sync())
					.child(card_preview()),
			)
			.child(
				div()
					.pt_4()
					.accessibility(|a| a.live_region(LiveRegion::Polite))
					.child(format!("Status: {}", self.status)),
			)
			// Past the bottom of a phone's screen, so that the status line above stays on it.
			.child(
				div()
					.flex()
					.gap_2()
					.pt_4()
					.child(Self::message(cx))
					.child(plans())
					.child(Self::save(cx)),
			)
	}
}

impl Settings {
	fn advanced(&self, cx: &mut Context<Self>) -> Div {
		let toggle = cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
			let (advanced, shown) = match settings.advanced {
				Advanced::Collapsed => (Advanced::Expanded { tip: true }, "shown"),
				Advanced::Expanded { .. } => (Advanced::Collapsed, "hidden"),
			};
			settings.advanced = advanced;
			settings.status = format!("Advanced {shown}").into();
			cx.notify();
		});
		let dismiss_tip = cx.listener(|settings: &mut Self, _: &DismissAction, _, cx| {
			settings.advanced = Advanced::Expanded { tip: false };
			settings.status = "Tip dismissed".into();
			cx.notify();
		});
		let tip = match self.advanced {
			Advanced::Collapsed => None,
			Advanced::Expanded { tip } => Some(tip),
		};
		let click = if tip.is_some() {
			"Hide developer options"
		} else {
			"Show developer options"
		};
		let button = button("advanced", "Advanced")
			.accessibility(|a| a.expanded(tip.is_some()).click_label(click))
			.on_click(toggle);
		div().pt_2().child(button).when_some(tip, |section, tip| {
			section.child(
				div()
					.p_4()
					.accessibility(|a| a.pane_title("Advanced settings"))
					.child("Developer options")
					.when(tip, |pane| {
						pane.child(
							div()
								.pt_2()
								.on_dismiss_action(dismiss_tip)
								.child("Tip: a service steps the volume by 5"),
						)
					}),
			)
		})
	}

	fn message(cx: &mut Context<Self>) -> Div {
		let act = cx.listener(|settings: &mut Self, action: &CustomAction, _, cx| {
			settings.status = format!("Message {}", action.label).into();
			cx.notify();
		});
		div()
			.p_4()
			.bg(rgb(0x2b_2d31))
			.test_tag("message")
			.accessibility(|a| {
				a.role_description("Message")
					.merge_descendants()
					.custom_actions(["Archive", "Delete"])
					.traversal_before("save")
			})
			.on_custom_action(act)
			.child("Inbox")
			.child("2 new")
	}

	fn save(cx: &mut Context<Self>) -> Stateful<Div> {
		button("save", "Save")
			.test_tag("save")
			.accessibility(|a| a.role(Role::Button).traversal_after("message"))
			.on_click(
				cx.listener(|settings: &mut Self, _: &ClickEvent, window, cx| {
					window.announce_for_accessibility("Settings saved");
					settings.status = "Saved".into();
					cx.notify();
				}),
			)
	}

	fn edit_name(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
		let toggle_editing = cx.listener(|settings: &mut Self, _: &ClickEvent, window, cx| {
			let input = settings.name.state.read(cx).focus_handle().clone();
			let editing = !input.is_focused(window);
			if editing {
				input.focus(window, cx);
			} else {
				window.blur(cx);
			}
			let editing = if editing { "on" } else { "off" };
			settings.status = format!("Editing name {editing}").into();
			cx.notify();
		});
		let editing = self.name.state.read(cx).focus_handle().is_focused(window);
		button("edit-name", "Edit name")
			.when(editing, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(editing))
			.on_click(toggle_editing)
	}

	fn label_name(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		let labelled = self.name.labelled;
		button("label-name", "Label name")
			.when(labelled, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(labelled))
			.on_click(cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
				settings.name.labelled = !settings.name.labelled;
				let labelled = if settings.name.labelled { "on" } else { "off" };
				settings.status = format!("Name label {labelled}").into();
				cx.notify();
			}))
	}

	fn name(&self, cx: &mut Context<Self>) -> Div {
		let toggle_required = cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
			settings.name.required = !settings.name.required;
			let required = if settings.name.required { "on" } else { "off" };
			settings.status = format!("Name required {required}").into();
			cx.notify();
		});
		let toggle_hidden = cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
			settings.name.hidden = !settings.name.hidden;
			let hidden = if settings.name.hidden { "on" } else { "off" };
			settings.status = format!("Name hidden {hidden}").into();
			cx.notify();
		});
		let required = self.name.required;
		let hidden = self.name.hidden;
		let name = self.name.state.read(cx).text();
		let error = if required && name.is_empty() {
			Some("Enter a name")
		} else if name.chars().count() > NAME_LIMIT {
			Some("")
		} else {
			None
		};
		let label = match (self.name.labelled, required) {
			(false, _) => None,
			(true, true) => Some("Name (required)"),
			(true, false) => Some("Name"),
		};
		div()
			.flex()
			.gap_2()
			.child(
				text_input(&self.name.state)
					.flex_1()
					.p_4()
					.bg(rgb(0x2b_2d31))
					.hint("First and last")
					.when(hidden, |input| input.input_type(InputType::Password))
					.accessibility(|a| {
						let a = match label {
							Some(label) => a.label(label),
							None => a,
						};
						match error {
							Some(error) => a.error(error),
							None => a,
						}
					}),
			)
			.child(
				button("require-name", "Require name")
					.when(required, |checkbox| checkbox.bg(rgb(0x23_a55a)))
					.accessibility(|a| a.role(Role::Checkbox).checked(required))
					.on_click(toggle_required),
			)
			.child(
				button("hide-name", "Hide name")
					.when(hidden, |checkbox| checkbox.bg(rgb(0x23_a55a)))
					.accessibility(|a| a.role(Role::Checkbox).checked(hidden))
					.on_click(toggle_hidden),
			)
	}

	fn volume(&self, cx: &mut Context<Self>) -> Div {
		let adjust = cx.listener(|settings: &mut Self, action: &RangeAction, _, cx| {
			let Some(volume) = adjusted(settings.volume, *action, &VOLUMES, VOLUME_STEP) else {
				return;
			};
			settings.volume = volume;
			settings.status = format!("Volume {volume}").into();
			cx.notify();
		});
		let volume = self.volume;
		let level = if volume <= *VOLUMES.start() {
			"Muted"
		} else if volume >= *VOLUMES.end() {
			"Full"
		} else {
			""
		};
		div()
			.p_4()
			.accessibility(|a| {
				a.role(Role::Slider)
					.label("Volume")
					.range(VOLUMES, volume)
					.state_description(level)
			})
			.on_range_action(adjust)
			.child(format!("Volume: {volume}"))
			.child(
				div()
					.mt_2()
					.h_2()
					.w(relative(volume / VOLUMES.end()))
					.bg(rgb(0x58_65f2)),
			)
	}

	fn sample(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		let adjust = cx.listener(|settings: &mut Self, action: &RangeAction, _, cx| {
			let Some(size) = adjusted(settings.text_size, *action, &TEXT_SIZES, TEXT_SIZE_STEP)
			else {
				return;
			};
			settings.text_size = size;
			settings.status = format!("Text size {size}").into();
			cx.notify();
		});
		let size = self.text_size;
		// The box is shorter than the sample at every size, so that it scrolls.
		div()
			.id("text-size")
			.overflow_y_scroll()
			.h(px(64.))
			.px_4()
			.bg(rgb(0x2b_2d31))
			.text_size(px(size))
			.when(self.size_slider, |sample| {
				sample
					.accessibility(|a| {
						a.role(Role::Slider)
							.label("Text size")
							.range(TEXT_SIZES, size)
					})
					.on_range_action(adjust)
			})
			.child(format!("Text size: {size}"))
			.children((1..=5).map(|line| format!("Sample line {line}")))
	}

	fn size_slider(&self, cx: &mut Context<Self>) -> Stateful<Div> {
		let slider = self.size_slider;
		button("size-slider", "Size slider")
			.when(slider, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(slider))
			.on_click(cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
				settings.size_slider = !settings.size_slider;
				let slider = if settings.size_slider { "on" } else { "off" };
				settings.status = format!("Size slider {slider}").into();
				cx.notify();
			}))
	}

	fn notifications(&self, cx: &mut Context<Self>) -> Div {
		let toggle_all = cx.listener(|settings: &mut Self, _: &ClickEvent, _, cx| {
			let on = settings.all_notifications() != Toggled::True;
			settings.notifications = [on; 2];
			let on = if on { "on" } else { "off" };
			settings.status = format!("Notifications {on}").into();
			cx.notify();
		});
		let all = self.all_notifications();
		let checkbox = button("notifications", "Notifications")
			.when(all == Toggled::True, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(all))
			.on_click(toggle_all);
		let each = div()
			.flex()
			.gap_2()
			.pl_4()
			.child(self.channel(0, "Email", cx))
			.child(self.channel(1, "Push", cx));
		div().child(checkbox).child(each)
	}

	fn all_notifications(&self) -> Toggled {
		match self.notifications {
			[true, true] => Toggled::True,
			[false, false] => Toggled::False,
			_ => Toggled::Mixed,
		}
	}

	fn channel(&self, index: usize, label: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
		let toggle = cx.listener(move |settings: &mut Self, _: &ClickEvent, _, cx| {
			let on = !settings.notifications[index];
			settings.notifications[index] = on;
			let on = if on { "on" } else { "off" };
			settings.status = format!("{label} {on}").into();
			cx.notify();
		});
		let on = self.notifications[index];
		button(label, label)
			.when(on, |checkbox| checkbox.bg(rgb(0x23_a55a)))
			.accessibility(|a| a.role(Role::Checkbox).checked(on))
			.on_click(toggle)
	}

	fn tab(
		&self, id: &'static str, label: &'static str, page: Page, cx: &mut Context<Self>,
	) -> Stateful<Div> {
		let choose = cx.listener(move |settings: &mut Self, _: &ClickEvent, _, cx| {
			settings.page = page;
			settings.status = format!("Tab {label}").into();
			cx.notify();
		});
		let chosen = self.page == page;
		button(id, label)
			.when(chosen, |tab| tab.bg(rgb(0x58_65f2)))
			.accessibility(|a| a.role(Role::Tab).selected(chosen))
			.on_click(choose)
	}

	fn unit(
		&self, id: &'static str, label: &'static str, imperial: bool, cx: &mut Context<Self>,
	) -> Stateful<Div> {
		let choose = cx.listener(move |settings: &mut Self, _: &ClickEvent, _, cx| {
			settings.imperial = imperial;
			settings.status = format!("Units {label}").into();
			cx.notify();
		});
		let chosen = self.imperial == imperial;
		button(id, label)
			.when(chosen, |unit| unit.bg(rgb(0x58_65f2)))
			.accessibility(|a| a.selected(chosen))
			.on_click(choose)
	}
}

fn backup() -> Div {
	div()
		.p_4()
		.bg(rgb(0x5c_2b2b))
		.accessibility(|a| a.error("Last backup failed"))
		.child("Backup")
}

fn sync() -> Div {
	div()
		.p_4()
		.accessibility(|a| {
			a.role(Role::ProgressIndicator)
				.state_description("Syncing photos")
		})
		.child("Sync")
}

fn card_preview() -> Div {
	div()
		.flex()
		.gap_2()
		.items_center()
		.p_4()
		.bg(rgb(0x2b_2d31))
		.accessibility(Accessibility::hidden)
		.child("Card preview")
		.child(
			div()
				.p_2()
				.bg(rgb(0x3b_3d44))
				.accessibility(|a| a.role(Role::Button).label("Try the card").hidden())
				.child("Try it"),
		)
}

fn plans() -> Div {
	let plan = |label: &'static str, column| {
		div()
			.p_4()
			.bg(rgb(0x3b_3d44))
			.accessibility(|a| {
				a.collection_item(CollectionItemInfo {
					row: 0,
					row_span: 1,
					column,
					column_span: 1,
					heading: false,
				})
			})
			.child(label)
	};
	div()
		.flex()
		.gap_2()
		.test_tag("plans")
		.accessibility(|a| {
			a.collection(CollectionInfo {
				rows: 1,
				columns: 2,
			})
		})
		.child(plan("Free", 0))
		.child(plan("Pro", 1))
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
	div()
		.id(id)
		.p_4()
		.bg(rgb(0x3b_3d44))
		.active(|style| style.bg(rgb(0x47_52c4)))
		.child(label)
}

fn adjusted(
	value: f32, action: RangeAction, range: &RangeInclusive<f32>, step: f32,
) -> Option<f32> {
	match action {
		RangeAction::Set(to) => Some(to.round()),
		RangeAction::Increment => Some((value + step).min(*range.end())),
		RangeAction::Decrement => Some((value - step).max(*range.start())),
		_ => None,
	}
}

/// Opens the app's window, with the volume at half and nothing changed yet.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Settings>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Settings {
			remember: false,
			notifications: [false; 2],
			volume: 50.,
			text_size: 16.,
			size_slider: true,
			imperial: false,
			page: Page::General,
			advanced: Advanced::Collapsed,
			status: "nothing changed yet".into(),
			name: Name {
				state: cx.new(TextInputState::new),
				required: false,
				hidden: false,
				labelled: true,
			},
		})
	})
}
