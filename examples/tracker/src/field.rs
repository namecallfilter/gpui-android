use gpui::android::{AccessibleElement, TextInput};
use gpui::components::{IconButton, Theme, TypeStyleExt};
use gpui::prelude::*;
use gpui::{App, ReadGlobal, SharedString, Window, div, px, transparent_black};

/// Tonal text field around a caller-configured [`TextInput`] (Material's `TextField` does not
/// expose input masks or autofill hints), with optional trailing action and error/help text.
#[derive(IntoElement)]
pub struct Field {
	label: SharedString,
	input: TextInput,
	action: Option<IconButton>,
	problem: Option<SharedString>,
	help: Option<SharedString>,
}

impl Field {
	pub fn new(label: impl Into<SharedString>, input: TextInput) -> Self {
		Self {
			label: label.into(),
			input,
			action: None,
			problem: None,
			help: None,
		}
	}

	pub fn action(mut self, action: IconButton) -> Self {
		self.action = Some(action);
		self
	}

	/// What is wrong with what the field has, which outlines it in the error color.
	pub fn problem(mut self, problem: Option<&'static str>) -> Self {
		self.problem = problem.map(SharedString::from);
		self
	}

	pub fn help(mut self, help: impl Into<SharedString>) -> Self {
		self.help = Some(help.into());
		self
	}
}

impl RenderOnce for Field {
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
		let theme = Theme::global(cx);
		let scheme = theme.colors.scheme(window);
		let type_scale = &theme.typography;
		let (accent, outline) = match self.problem {
			Some(_) => (scheme.error, scheme.error.into()),
			None => (scheme.on_surface_variant, transparent_black()),
		};
		let input = self
			.input
			.w_full()
			.type_style(type_scale.body_large)
			.text_color(scheme.on_surface)
			.hint_color(scheme.on_surface_variant)
			.cursor_color(scheme.primary);
		let input = match &self.problem {
			Some(problem) => input.accessibility(|a| a.error(problem.clone())),
			None => input,
		};
		let under = self.problem.clone().or(self.help);
		div()
			.flex()
			.flex_col()
			.gap(px(4.))
			.child(
				div()
					.flex()
					.items_center()
					.gap(px(12.))
					.min_h(px(64.))
					.pl(px(16.))
					.pr(px(if self.action.is_some() { 4. } else { 16. }))
					.py(px(8.))
					.rounded(px(16.))
					.border_2()
					.border_color(outline)
					.bg(scheme.surface_container_highest)
					.child(
						div()
							.flex_1()
							.flex()
							.flex_col()
							.gap(px(2.))
							.child(
								div()
									.type_style(type_scale.label_medium)
									.text_color(accent)
									.child(self.label),
							)
							.child(input),
					)
					.children(self.action),
			)
			.children(under.map(|under| {
				div()
					.px(px(16.))
					.type_style(type_scale.body_small)
					.text_color(accent)
					.child(under)
			}))
	}
}
