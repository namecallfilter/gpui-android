use std::rc::Rc;

use gpui::android::{Overlay, StyledExt, overlay};
use gpui::components::{ColorScheme, MaterialShape, Shapes, Theme, TypeStyleExt, Typography};
use gpui::material_symbols::Symbol;
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Canvas, Div, PathBuilder, Pixels, ReadGlobal, Rgba, SharedString, Svg, Window,
	canvas, div, px,
};

use crate::component::{Category, Component};

pub(crate) struct Ui {
	pub(crate) scheme: Rc<ColorScheme>,
	pub(crate) type_scale: Typography,
	pub(crate) shapes: Shapes,
}

const PANEL_PADDING: Pixels = px(20.);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Accent {
	pub(crate) container: Rgba,
	pub(crate) on_container: Rgba,
	pub(crate) shape: Rgba,
	pub(crate) on_shape: Rgba,
}

impl Ui {
	pub(crate) fn of(window: &Window, cx: &App) -> Self {
		let theme = Theme::global(cx);
		Self {
			scheme: theme.colors.scheme(window),
			type_scale: theme.typography.clone(),
			shapes: theme.shapes,
		}
	}

	pub(crate) fn sample(
		&self, title: impl Into<SharedString>, caption: impl Into<SharedString>,
		samples: impl IntoElement,
	) -> Div {
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.child(
				div()
					.px(px(4.))
					.text_color(self.scheme.on_surface)
					.type_style(self.type_scale.title_medium_emphasized)
					.child(title.into()),
			)
			.child(self.caption(caption).px(px(4.)))
			.child(
				div()
					.mt(px(4.))
					.p(PANEL_PADDING)
					.flex()
					.flex_col()
					.gap_y(px(16.))
					.rounded(self.shapes.extra_large)
					.bg(self.scheme.surface)
					.border(px(1.))
					.border_overlay()
					.border_color(self.scheme.outline_variant)
					.text_color(self.scheme.on_surface)
					.type_style(self.type_scale.body_medium)
					.child(samples),
			)
	}

	pub(crate) fn full_width() -> Div {
		div().flex().flex_col().mx(-PANEL_PADDING)
	}

	pub(crate) fn flush_top(&self) -> Div {
		Self::full_width()
			.mt(-PANEL_PADDING)
			.rounded_t(self.shapes.extra_large)
			.overflow_hidden()
	}

	pub(crate) fn caption(&self, text: impl Into<SharedString>) -> Div {
		div()
			.text_color(self.scheme.on_surface_variant)
			.type_style(self.type_scale.body_medium)
			.child(text.into())
	}

	pub(crate) fn label(&self, text: impl Into<SharedString>) -> Div {
		div()
			.text_color(self.scheme.on_surface_variant)
			.type_style(self.type_scale.label_large)
			.child(text.into())
	}

	pub(crate) fn status(&self, text: impl Into<SharedString>) -> Div {
		div().flex().child(
			div()
				.px(px(12.))
				.py(px(6.))
				.rounded_full()
				.bg(self.scheme.secondary_container)
				.text_color(self.scheme.on_secondary_container)
				.type_style(self.type_scale.label_large)
				.child(text.into()),
		)
	}

	pub(crate) fn icon(&self, symbol: Symbol) -> Svg {
		symbol
			.svg()
			.size(px(24.))
			.text_color(self.scheme.on_surface_variant)
	}

	pub(crate) fn accent(&self, category: Category) -> Accent {
		let scheme = &self.scheme;
		match category {
			Category::Actions | Category::Communication | Category::Foundations => Accent {
				container: scheme.primary_container,
				on_container: scheme.on_primary_container,
				shape: scheme.primary,
				on_shape: scheme.on_primary,
			},
			Category::Containment | Category::Navigation => Accent {
				container: scheme.secondary_container,
				on_container: scheme.on_secondary_container,
				shape: scheme.secondary,
				on_shape: scheme.on_secondary,
			},
			Category::Selection | Category::TextInputs => Accent {
				container: scheme.tertiary_container,
				on_container: scheme.on_tertiary_container,
				shape: scheme.tertiary,
				on_shape: scheme.on_tertiary,
			},
		}
	}

	pub(crate) fn emblem(&self, component: Component, size: Pixels) -> Div {
		let accent = self.accent(component.category());
		emblem(
			component.shape(),
			component.icon(),
			accent.shape,
			accent.on_shape,
			size,
		)
	}

	pub(crate) fn frame(&self, height: Pixels) -> Div {
		div()
			.relative()
			.w_full()
			.h(height)
			.flex()
			.flex_col()
			.overflow_hidden()
			.rounded(self.shapes.large)
			.border_1()
			.border_color(self.scheme.outline_variant)
			.bg(self.scheme.surface)
			.text_color(self.scheme.on_surface)
	}

	pub(crate) fn full_screen(&self) -> Overlay {
		overlay()
			.modal()
			.bg(self.scheme.surface)
			.text_color(self.scheme.on_surface)
			.type_style(self.type_scale.body_large)
	}

	pub(crate) fn rows(&self, count: usize) -> Vec<AnyElement> {
		let containers = [
			(
				self.scheme.primary_container,
				self.scheme.on_primary_container,
			),
			(
				self.scheme.secondary_container,
				self.scheme.on_secondary_container,
			),
			(
				self.scheme.tertiary_container,
				self.scheme.on_tertiary_container,
			),
		];
		(0..count)
			.map(|row| {
				let (container, on_container) = containers[row % containers.len()];
				let (title, line) = SAMPLE_ROWS[row % SAMPLE_ROWS.len()];
				div()
					.flex()
					.items_center()
					.gap_x(px(16.))
					.px(px(16.))
					.py(px(12.))
					.child(
						div()
							.flex()
							.flex_none()
							.items_center()
							.justify_center()
							.size(px(40.))
							.rounded_full()
							.bg(container)
							.text_color(on_container)
							.type_style(self.type_scale.title_medium)
							.child(&title[..1]),
					)
					.child(
						div()
							.flex()
							.flex_col()
							.min_w_0()
							.child(
								div()
									.type_style(self.type_scale.body_large)
									.text_color(self.scheme.on_surface)
									.child(title),
							)
							.child(
								div()
									.truncate()
									.type_style(self.type_scale.body_medium)
									.text_color(self.scheme.on_surface_variant)
									.child(line),
							),
					)
					.into_any_element()
			})
			.collect()
	}
}

const SAMPLE_ROWS: [(&str, &str); 8] = [
	(
		"Ali Connors",
		"Brunch this weekend? I'll be in your neighborhood",
	),
	(
		"Summer BBQ",
		"Wish I could come, but I'm out of town this weekend",
	),
	(
		"Sandra Adams",
		"Do you have Paris recommendations? Have you ever been?",
	),
	(
		"Trevor Hansen",
		"Have any ideas about what we should get Heidi?",
	),
	(
		"Britta Holt",
		"We should eat this: grate, squash, corn and tomatillo tacos",
	),
	(
		"Oui oui",
		"Thinking of a trip to France, any must-see spots?",
	),
	(
		"Birthday gift",
		"Ideas on what to get for the party next week",
	),
	("Recipe to try", "A slow-cooked ragu that is worth the wait"),
];

pub(crate) fn emblem(
	shape: MaterialShape, symbol: Symbol, color: Rgba, on_shape: Rgba, size: Pixels,
) -> Div {
	div()
		.relative()
		.flex_none()
		.size(size)
		.child(filled(shape, color).absolute().inset_0())
		.child(
			div()
				.absolute()
				.inset_0()
				.flex()
				.items_center()
				.justify_center()
				.child(symbol.svg().size(size * 0.45).text_color(on_shape)),
		)
}

pub(crate) fn filled(shape: MaterialShape, color: Rgba) -> Canvas<()> {
	let polygon = shape.polygon();
	canvas(
		|_, _, _| (),
		move |bounds, (), window, _| {
			let mut builder = PathBuilder::fill();
			polygon.add_to(&mut builder, bounds);
			let path = builder
				.build()
				.expect("Material's shapes have finite points");
			window.paint_path(path, color);
		},
	)
}
