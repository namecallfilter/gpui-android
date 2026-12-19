use std::mem;
use std::ops::RangeInclusive;

use gpui_android_wire::{LiveRegion, Role, Toggled, ValueRange};

use crate::listeners::ElementListener;
use crate::{App, InteractiveElement, SharedString, Window};

/// What an element tells accessibility services of itself, beside what it shows.
///
/// An element that is given none of it is told as Android tells a view: a service reads the text
/// in it, and offers to click it if it has a click listener. What each part is on Android is said
/// on its method.
///
/// # Examples
///
/// ```
/// use gpui::android::{AccessibleElement, Role};
/// use gpui::div;
/// use gpui::prelude::*;
///
/// let volume = 0.4;
/// let slider = div()
/// 	.accessibility(|a| {
/// 		a.role(Role::Slider)
/// 			.label("Volume")
/// 			.range(0.0..=1.0, volume)
/// 	})
/// 	.on_range_action(|action, _, _| println!("asked for {action:?}"));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct Accessibility {
	pub(crate) label: SharedString,
	pub(crate) role: Option<Role>,
	pub(crate) checked: Option<Toggled>,
	pub(crate) selected: Option<bool>,
	pub(crate) expanded: Option<bool>,
	pub(crate) disabled: bool,
	pub(crate) range: Option<ValueRange>,
	pub(crate) state_description: SharedString,
	pub(crate) live_region: LiveRegion,
	pub(crate) pane_title: SharedString,
	pub(crate) error: Option<SharedString>,
	pub(crate) hidden: bool,
	pub(crate) selectable_group: bool,
	pub(crate) test_tag: SharedString,
	pub(crate) click_label: SharedString,
	pub(crate) long_press_label: SharedString,
}

impl Accessibility {
	/// What a service reads for the element in place of the text in it, which is the view's
	/// content description. An empty label is none.
	///
	/// A labelled [text input](crate::android::text_input) that is not a password keeps exactly
	/// what it holds as its node's text, which a screen reader measures to select and edit it. On
	/// Android its label is the node's hint text, followed by the input's own hint, while it is
	/// empty, as it is in the text of the view's events, and the node's tooltip text once it has
	/// text, and a password's label is its node's content description. Once it has text, the
	/// content description of its input focus event is its text and label, or a password's label
	/// alone, since a screen reader that does not move its own focus to it reads only that event.
	pub fn label(mut self, label: impl Into<SharedString>) -> Self {
		self.label = label.into();
		self
	}

	/// What the element is, which a service tells the user and which decides what it offers to do
	/// with it. On Android a role is the class name of the view's accessibility node, that of the
	/// widget of that kind: `Button`, `CheckBox`, `Switch`, `RadioButton`, `SeekBar`,
	/// `ProgressBar` and `ImageView`. A heading is a node that is one. A tab has no class name but
	/// the role description "Tab", in the user's language: a selected one is not offered a click, and
	/// one that becomes selected tells services so. Nor is a selected radio button offered a click.
	pub fn role(mut self, role: Role) -> Self {
		self.role = Some(role);
		self
	}

	/// Whether the element is checked, which makes it something that can be. `true` and `false`
	/// convert to a [`Toggled`]. One that is checked in part is told so from Android 16 on, and as
	/// one that is not before that, with the [state](Self::state_description) "Partially checked".
	pub fn checked(mut self, checked: impl Into<Toggled>) -> Self {
		self.checked = Some(checked.into());
		self
	}

	/// Whether the element is the one chosen of those beside it, as a tab or a radio button is,
	/// which makes it something that can be. On Android a tab's node is selected, and any other's
	/// is checkable, checked while the element is selected, in place of what
	/// [`checked`](Self::checked) says, as Compose tells them.
	pub fn selected(mut self, selected: bool) -> Self {
		self.selected = Some(selected);
		self
	}

	/// Whether what the element shows and hides is shown, which makes it something that can be.
	/// A service offers to collapse an element that is expanded and to expand one that is not,
	/// and either of those is a click on the element, so it is offered only for an element with a
	/// click listener. From Android 16 on the state is also told as it is.
	pub fn expanded(mut self, expanded: bool) -> Self {
		self.expanded = Some(expanded);
		self
	}

	/// Whether the element is told as one that does nothing for now. A service still asks the
	/// element for what it offers: its listeners decide what that does.
	pub fn disabled(mut self, disabled: bool) -> Self {
		self.disabled = disabled;
		self
	}

	/// The range of the element's value, as a slider or a progress indicator has one, and where
	/// in it the value is. A value outside the range is told as the end it is past, as Android's
	/// progress bars clamp theirs.
	///
	/// A service can ask to set the value, or to move it a step, only of an element that is given
	/// a listener with [`AccessibleElement::on_range_action`].
	///
	/// # Panics
	///
	/// Panics if the range ends before it starts, or a number is not finite.
	pub fn range(mut self, range: RangeInclusive<f32>, value: f32) -> Self {
		let (min, max) = range.into_inner();
		assert!(
			min.is_finite() && max.is_finite() && value.is_finite() && min <= max,
			"invalid accessibility range {min}..={max} with the value {value}"
		);
		self.range = Some(ValueRange {
			min,
			max,
			value: value.clamp(min, max),
		});
		self
	}

	/// What a service reads as the element's state, in place of what it would make of whether the
	/// element is checked or of where its value is in its range, such as a percentage. An empty
	/// description is none. On Android it is the view's state description, and services are told
	/// when it changes.
	///
	/// An element that is given none has the one that Compose gives it, in the user's language:
	/// "Selected" or "Not selected" where it can be [selected](Self::selected) and is not a tab,
	/// "Partially checked" where it is [checked](Self::checked) in part, "On" or "Off" for a switch,
	/// and "In progress" for a progress indicator that has no [range](Self::range).
	pub fn state_description(mut self, state_description: impl Into<SharedString>) -> Self {
		self.state_description = state_description.into();
		self
	}

	/// Whether a service tells the user of a change to the element, or to what is in it, as it
	/// happens, wherever the user is: a change of its text, its label or its state.
	pub fn live_region(mut self, live_region: LiveRegion) -> Self {
		self.live_region = live_region;
		self
	}

	/// The title of the pane that the element is: a part of the window that comes and goes as a
	/// window would, such as a dialog or a sheet. Services are told when the pane appears, with
	/// its title, and when it goes, as they are told of a window. An empty title is none. On
	/// Android it is the view's accessibility pane title.
	pub fn pane_title(mut self, pane_title: impl Into<SharedString>) -> Self {
		self.pane_title = pane_title.into();
		self
	}

	/// Tells the element as one whose value is not valid, with `error` as what a service reads of
	/// why, as Compose's `error` semantics has it. An empty error is told as "Invalid input", in the
	/// user's language. On Android the node is content-invalid and `error` is its error.
	pub fn error(mut self, error: impl Into<SharedString>) -> Self {
		self.error = Some(error.into());
		self
	}

	/// Keeps the element and what is in it from accessibility services, which neither read them
	/// nor move to them, whatever else the element tells them, as Compose's
	/// `clearAndSetSemantics {}` does. On Android the view's importance for accessibility is
	/// `IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS`.
	pub fn hidden(mut self) -> Self {
		self.hidden = true;
		self
	}

	/// Makes the element a group of the elements in it that are given [`selected`](Self::selected),
	/// as a row of tabs is: the nearest ones that tell services anything, passing through those that
	/// tell them nothing. Services are told how many those elements are, in one row or one column as
	/// their middles lie, and each of them its place among them, which a screen reader says as "2 of
	/// 3". On Android these are the collection info of the element's node and the collection item
	/// info of each of those elements' nodes.
	pub fn selectable_group(mut self) -> Self {
		self.selectable_group = true;
		self
	}

	/// What a click on the element does, which a service tells the user in place of only that it
	/// can be clicked, as Compose's `onClickLabel` is: a screen reader says "Double-tap to" and the
	/// label. An empty label is none. On Android it is the label of the node's `ACTION_CLICK`.
	pub fn click_label(mut self, label: impl Into<SharedString>) -> Self {
		self.click_label = label.into();
		self
	}

	/// What a long press on the element does, which a service tells the user in place of only that
	/// it can be long pressed, as Compose's `onLongClickLabel` is. An empty label is none. On
	/// Android it is the label of the node's `ACTION_LONG_CLICK`.
	///
	/// The long presses of a click target inside an element that takes them go to that element's
	/// [listener](crate::android::GestureElement::on_long_press), so the target's long press has
	/// that element's label, in place of its own.
	pub fn long_press_label(mut self, label: impl Into<SharedString>) -> Self {
		self.long_press_label = label.into();
		self
	}

	/// Tells what `other` tells, in place of what this tells of the same: each text that it gives,
	/// each value that it sets and each flag that it raises.
	pub(crate) fn merge(&mut self, other: Self) {
		let Self {
			label,
			role,
			checked,
			selected,
			expanded,
			disabled,
			range,
			state_description,
			live_region,
			pane_title,
			error,
			hidden,
			selectable_group,
			test_tag,
			click_label,
			long_press_label,
		} = other;
		for (own, given) in [
			(&mut self.label, label),
			(&mut self.state_description, state_description),
			(&mut self.pane_title, pane_title),
			(&mut self.test_tag, test_tag),
			(&mut self.click_label, click_label),
			(&mut self.long_press_label, long_press_label),
		] {
			if !given.is_empty() {
				*own = given;
			}
		}
		self.role = role.or(self.role);
		self.checked = checked.or(self.checked);
		self.selected = selected.or(self.selected);
		self.expanded = expanded.or(self.expanded);
		self.disabled |= disabled;
		self.range = range.or(self.range);
		if live_region != LiveRegion::Off {
			self.live_region = live_region;
		}
		self.error = error.or(self.error.take());
		self.hidden |= hidden;
		self.selectable_group |= selectable_group;
	}
}

impl Default for Accessibility {
	/// What an element that is told as Android tells a view has.
	fn default() -> Self {
		Self {
			label: SharedString::default(),
			role: None,
			checked: None,
			selected: None,
			expanded: None,
			disabled: false,
			range: None,
			state_description: SharedString::default(),
			live_region: LiveRegion::Off,
			pane_title: SharedString::default(),
			error: None,
			hidden: false,
			selectable_group: false,
			test_tag: SharedString::default(),
			click_label: SharedString::default(),
			long_press_label: SharedString::default(),
		}
	}
}

/// What an accessibility service asks of the range of an element, as a screen reader does when
/// the user moves a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum RangeAction {
	/// Set the value to this one, which is in the range that the element showed.
	Set(f32),
	/// Move the value a step up. How far a step goes is the app's to say: Android's own sliders
	/// move a twentieth of their range.
	Increment,
	/// Move the value a step down.
	Decrement,
}

/// An accessibility service's dismiss of an element, as a screen reader asks for when the user
/// dismisses a snackbar or a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DismissAction;

/// What this engine adds to [`InteractiveElement`]: what an element tells accessibility services,
/// and what it does with what they ask of it.
///
/// A click that a service makes reaches the element's click listeners as one whose
/// [`source`](crate::ClickEvent::source) is [`ClickSource::Accessibility`](crate::android::ClickSource::Accessibility).
///
/// A list takes only a label, a live region and a pane title of these: Android's list describes
/// itself to the services.
pub trait AccessibleElement: InteractiveElement {
	/// Changes what the element tells accessibility services, which is passed to `f` and replaced
	/// by what it returns.
	#[must_use]
	fn accessibility(mut self, f: impl FnOnce(Accessibility) -> Accessibility) -> Self {
		let accessibility: &mut Accessibility = self
			.interactivity()
			.extras_mut()
			.accessibility
			.get_or_insert_default();
		*accessibility = f(mem::take(accessibility));
		self
	}

	/// Tags the element for tests, which find its node by `tag`: a headless one with `TestApp::find_tag`, and one
	/// on Android by the tag of the node's view, as Espresso's `withTagValue` matches it, or by the resource name of
	/// the view's accessibility node, as UI Automator's `By.res` matches it. An empty tag is none.
	#[must_use]
	fn test_tag(self, tag: impl Into<SharedString>) -> Self {
		let test_tag = tag.into();
		self.accessibility(|accessibility| Accessibility {
			test_tag,
			..accessibility
		})
	}

	/// Bind the given callback to what an accessibility service asks of the element's range.
	///
	/// A service asks only of an element that has a [range](Accessibility::range): it can then set
	/// the value to one in the range, and move it a step up while it is below the end and a step
	/// down while it is above the start. The element is told the same until the listener renders
	/// another value. Only the element's own listeners run, from the first added to the last,
	/// unless one of them calls [`App::stop_propagation`].
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_range_action(
		mut self, listener: impl Fn(&RangeAction, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.range_action
			.push(ElementListener::new(listener));
		self
	}

	/// Bind the given callback to an accessibility service's dismiss of the element, as a screen
	/// reader offers for a snackbar or a sheet.
	///
	/// An element with such a listener is offered to services as one they can dismiss, which on
	/// Android is the node's dismiss action, and which a screen reader names in the user's
	/// language. The listener decides what a dismiss does: the element is told the same until the
	/// listener renders it otherwise. Only the element's own listeners run, from the first added to
	/// the last, unless one of them calls [`App::stop_propagation`].
	///
	/// See [`Context::listener`](crate::Context::listener) to get access to a view's state from
	/// this callback.
	#[must_use]
	fn on_dismiss_action(
		mut self, listener: impl Fn(&DismissAction, &mut Window, &mut App) + 'static,
	) -> Self {
		self.interactivity()
			.listeners_mut()
			.dismiss_action
			.push(ElementListener::new(listener));
		self
	}
}

impl<E: InteractiveElement> AccessibleElement for E {}
