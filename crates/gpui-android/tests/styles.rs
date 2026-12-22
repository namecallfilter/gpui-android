//! Each [`Styled`] method sends the host something, or the crate docs list it among the styles
//! that have no effect.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui_android::android::TestApp;
use gpui_android::prelude::*;
use gpui_android::{
	BoxShadow, CursorStyle, Div, Entity, Font, FontFallbacks, FontFeatures, FontWeight, TextAlign,
	TextOverflow, Window, WindowOptions, blue, checkerboard, div, font, linear_color_stop,
	linear_gradient, pattern_slash, point, px, red, styled_reflection,
};
use gpui_android_wire::{Batch, Op, PropChange};

/// The crate docs, whose list of styles with no effect this checks.
const DOCS: &str = include_str!("../src/lib.rs");
/// The public API of `gpui-android-core`, which names every [`Styled`] method.
const API: &str = include_str!("../../../api/gpui-android-core.txt");

type Style = Rc<dyn Fn(Div) -> Div>;

struct Case {
	/// The method that the case calls.
	method: &'static str,
	/// What the crate docs call the style if it has no effect.
	name: &'static str,
	base: Style,
	styled: Style,
}

impl Case {
	fn new(method: &'static str, styled: fn(Div) -> Div) -> Self {
		Self::from(method, method, |div| div, styled)
	}

	fn from(
		method: &'static str, name: &'static str, base: fn(Div) -> Div, styled: fn(Div) -> Div,
	) -> Self {
		Self {
			method,
			name,
			base: Rc::new(base),
			styled: Rc::new(styled),
		}
	}
}

/// A case for each method that takes more than `self`, as the reflection gives only those that
/// don't. Each sets what is not the default.
#[expect(
	clippy::too_many_lines,
	reason = "a table of one case for each method that takes arguments"
)]
fn cases_with_arguments() -> Vec<Case> {
	vec![
		Case::new("aspect_ratio", |d| d.aspect_ratio(2.)),
		Case::new("bg", |d| d.bg(red())),
		Case::from(
			"bg",
			"linear_gradient",
			|d| d,
			|d| {
				d.bg(linear_gradient(
					45.,
					linear_color_stop(red(), 0.),
					linear_color_stop(blue(), 1.),
				))
			},
		),
		Case::from(
			"bg",
			"pattern_slash",
			|d| d,
			|d| d.bg(pattern_slash(red(), 2., 4.)),
		),
		Case::from(
			"bg",
			"checkerboard",
			|d| d,
			|d| d.bg(checkerboard(red(), 8.)),
		),
		Case::new("border", |d| d.border(px(2.))),
		Case::new("border_b", |d| d.border_b(px(2.))),
		Case::new("border_color", |d| d.border_1().border_color(red())),
		Case::new("border_l", |d| d.border_l(px(2.))),
		Case::new("border_r", |d| d.border_r(px(2.))),
		Case::new("border_t", |d| d.border_t(px(2.))),
		Case::new("border_x", |d| d.border_x(px(2.))),
		Case::new("border_y", |d| d.border_y(px(2.))),
		Case::new("bottom", |d| d.bottom(px(2.))),
		Case::new("col_end", |d| d.col_end(3)),
		Case::new("col_span", |d| d.col_span(2)),
		Case::new("col_start", |d| d.col_start(2)),
		Case::new("cursor", |d| d.cursor(CursorStyle::PointingHand)),
		Case::new("flex_basis", |d| d.flex_basis(px(20.))),
		Case::new("flex_grow", |d| d.flex_grow(2.)),
		Case::new("flex_shrink", |d| d.flex_shrink(2.)),
		Case::new("font", |d| d.font(font("Serif"))),
		Case::from(
			"font",
			"font_fallbacks",
			|d| d.font(font("Serif")),
			|d| {
				d.font(Font {
					fallbacks: Some(FontFallbacks::from_fonts(vec!["Noto Sans".into()])),
					..font("Serif")
				})
			},
		),
		Case::new("font_family", |d| d.font_family("Serif")),
		Case::new("font_features", |d| {
			d.font_features(FontFeatures::disable_ligatures())
		}),
		Case::new("font_weight", |d| d.font_weight(FontWeight::BOLD)),
		Case::new("gap", |d| d.gap(px(3.))),
		Case::new("gap_x", |d| d.gap_x(px(3.))),
		Case::new("gap_y", |d| d.gap_y(px(3.))),
		Case::new("grid_cols", |d| d.grid().grid_cols(3)),
		Case::new("grid_cols_max_content", |d| {
			d.grid().grid_cols_max_content(3)
		}),
		Case::new("grid_cols_min_content", |d| {
			d.grid().grid_cols_min_content(3)
		}),
		Case::new("grid_rows", |d| d.grid().grid_rows(3)),
		Case::new("grid_rows_max_content", |d| {
			d.grid().grid_rows_max_content(3)
		}),
		Case::new("grid_rows_min_content", |d| {
			d.grid().grid_rows_min_content(3)
		}),
		Case::new("h", |d| d.h(px(20.))),
		Case::new("inset", |d| d.inset(px(2.))),
		Case::new("left", |d| d.left(px(2.))),
		Case::new("line_clamp", |d| d.line_clamp(2)),
		Case::new("line_height", |d| d.line_height(px(30.))),
		Case::new("m", |d| d.m(px(2.))),
		Case::new("max_h", |d| d.max_h(px(20.))),
		Case::new("max_size", |d| d.max_size(px(20.))),
		Case::new("max_w", |d| d.max_w(px(20.))),
		Case::new("mb", |d| d.mb(px(2.))),
		Case::new("min_h", |d| d.min_h(px(20.))),
		Case::new("min_size", |d| d.min_size(px(20.))),
		Case::new("min_w", |d| d.min_w(px(20.))),
		Case::new("ml", |d| d.ml(px(2.))),
		Case::new("mr", |d| d.mr(px(2.))),
		Case::new("mt", |d| d.mt(px(2.))),
		Case::new("mx", |d| d.mx(px(2.))),
		Case::new("my", |d| d.my(px(2.))),
		Case::new("opacity", |d| d.opacity(0.5)),
		Case::new("p", |d| d.p(px(2.))),
		Case::new("pb", |d| d.pb(px(2.))),
		Case::new("pl", |d| d.pl(px(2.))),
		Case::new("pr", |d| d.pr(px(2.))),
		Case::new("pt", |d| d.pt(px(2.))),
		Case::new("px", |d| d.px(px(2.))),
		Case::new("py", |d| d.py(px(2.))),
		Case::new("right", |d| d.right(px(2.))),
		Case::new("rounded", |d| d.rounded(px(4.))),
		Case::new("rounded_b", |d| d.rounded_b(px(4.))),
		Case::new("rounded_bl", |d| d.rounded_bl(px(4.))),
		Case::new("rounded_br", |d| d.rounded_br(px(4.))),
		Case::new("rounded_l", |d| d.rounded_l(px(4.))),
		Case::new("rounded_r", |d| d.rounded_r(px(4.))),
		Case::new("rounded_t", |d| d.rounded_t(px(4.))),
		Case::new("rounded_tl", |d| d.rounded_tl(px(4.))),
		Case::new("rounded_tr", |d| d.rounded_tr(px(4.))),
		Case::new("row_end", |d| d.row_end(3)),
		Case::new("row_span", |d| d.row_span(2)),
		Case::new("row_start", |d| d.row_start(2)),
		Case::new("scrollbar_width", |d| d.scrollbar_width(px(8.))),
		Case::new("shadow", |d| {
			d.shadow(vec![BoxShadow {
				color: red(),
				offset: point(px(1.), px(2.)),
				blur_radius: px(3.),
				spread_radius: px(4.),
				inset: false,
			}])
		}),
		Case::from(
			"shadow",
			"BoxShadow::inset",
			|d| d,
			|d| {
				d.shadow(vec![BoxShadow {
					color: red(),
					offset: point(px(1.), px(2.)),
					blur_radius: px(3.),
					spread_radius: px(4.),
					inset: true,
				}])
			},
		),
		Case::new("size", |d| d.size(px(20.))),
		Case::new("text_align", |d| d.text_align(TextAlign::Center)),
		Case::new("text_bg", |d| d.text_bg(red())),
		Case::new("text_color", |d| d.text_color(red())),
		Case::from(
			"text_decoration_color",
			"text_decoration_color",
			Styled::underline,
			|d| d.underline().text_decoration_color(red()),
		),
		Case::new("text_overflow", |d| {
			d.text_overflow(TextOverflow::Truncate("…".into()))
		}),
		Case::from(
			"text_overflow",
			"TextOverflow::Truncate",
			|d| d.text_overflow(TextOverflow::Truncate("…".into())),
			|d| d.text_overflow(TextOverflow::Truncate("more".into())),
		),
		Case::new("text_size", |d| d.text_size(px(30.))),
		Case::new("top", |d| d.top(px(2.))),
		Case::new("w", |d| d.w(px(20.))),
	]
}

/// Shows a div with a text in it, styled as the probe says.
struct Screen {
	style: Style,
}

impl Render for Screen {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		(self.style)(div()).child("Aa")
	}
}

struct Probe {
	app: TestApp,
	screen: Entity<Screen>,
}

impl Probe {
	fn new() -> Self {
		let mut app = TestApp::new();
		let screen = app.update(|cx| {
			let screen = cx.new(|_| Screen {
				style: Rc::new(|div| div),
			});
			let root = screen.clone();
			cx.open_window(WindowOptions::default(), |_, _| root)
				.expect("the app has no window yet");
			screen
		});
		app.take_batches();
		Self { app, screen }
	}

	/// What the host is sent when `style` takes the place of the style shown: the id of each
	/// prop that is set or reset, and the kind of each other op.
	fn show(&mut self, style: Style) -> BTreeSet<String> {
		let screen = &self.screen;
		self.app.update(|cx| {
			screen.update(cx, |screen, cx| {
				screen.style = style;
				cx.notify();
			});
		});
		let mut sent = BTreeSet::new();
		for bytes in self.app.take_batches() {
			let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
			for op in batch.ops() {
				let Op::SetProps { props, .. } = op else {
					let op = format!("{op:?}");
					sent.insert(op[..op.find([' ', '(', '{']).unwrap_or(op.len())].to_owned());
					continue;
				};
				sent.extend(props.map(|change| match change {
					PropChange::Set(prop) => format!("{:?}", prop.id()),
					PropChange::Reset(id) => format!("{id:?}"),
					PropChange::Bind(binding) => format!("{binding:?}"),
				}));
			}
		}
		sent
	}

	/// What the host is sent when the case's style takes the place of its base.
	fn sends(&mut self, base: &Style, styled: &Style) -> BTreeSet<String> {
		self.show(Rc::clone(base));
		self.show(Rc::clone(styled))
	}
}

/// The names that the crate docs list among the styles with no effect. One that ends in `*`
/// stands for each name that starts with what is before it.
fn listed() -> Vec<&'static str> {
	let (_, list) = DOCS
		.split_once("//! - **Accepted, with no effect yet:**")
		.expect("the crate docs have a list of the styles with no effect");
	let list = list.split("//! - **").next().unwrap_or(list);
	list.split('`').skip(1).step_by(2).collect()
}

fn lists(entry: &str, name: &str) -> bool {
	entry
		.strip_suffix('*')
		.map_or(entry == name, |prefix| name.starts_with(prefix))
}

#[test]
fn each_style_method_sends_the_host_something_or_is_listed_as_having_no_effect() {
	let reflected: Vec<Case> = styled_reflection::methods::<Div>()
		.into_iter()
		.map(|method| Case {
			method: method.name,
			name: method.name,
			// A text decoration's thickness and wave change an underline, which a bare div lacks,
			// so each is compared with a thick wavy one, which none of them makes alone.
			base: if method.name.starts_with("text_decoration_") {
				Rc::new(|div: Div| div.underline().text_decoration_wavy().text_decoration_8())
			} else {
				Rc::new(|div| div)
			},
			styled: Rc::new(move |div| method.invoke(div)),
		})
		.collect();
	let with_arguments = cases_with_arguments();

	let methods: BTreeSet<&str> = API
		.lines()
		.filter_map(|line| line.strip_prefix("pub fn gpui::Styled::"))
		.filter(|rest| rest.contains("(self"))
		.filter_map(|rest| rest.split(['(', '<']).next())
		.collect();
	let called: BTreeSet<&str> = reflected
		.iter()
		.chain(&with_arguments)
		.map(|case| case.method)
		.collect();
	assert_eq!(
		called, methods,
		"`cases_with_arguments` has a case for each `Styled` method that takes more than `self`"
	);

	let mut probe = Probe::new();
	let mut sent: BTreeMap<BTreeSet<String>, Style> = BTreeMap::new();
	let mut effective = BTreeSet::new();
	let mut no_effect = BTreeSet::new();
	let mut silent = Vec::new();
	let cases = reflected
		.iter()
		.map(|case| (case, true))
		.chain(with_arguments.iter().map(|case| (case, false)));
	for (case, reflected) in cases {
		let changes = probe.sends(&case.base, &case.styled);
		if !changes.is_empty() {
			effective.insert(case.name);
			sent.entry(changes)
				.or_insert_with(|| Rc::clone(&case.styled));
		} else if reflected {
			silent.push(case);
		} else {
			no_effect.insert(case.name);
		}
	}
	// A method that sends nothing alone, as one that sets what is already the default does, has an
	// effect if it changes what another style sends.
	for case in silent {
		let overrides = sent.values().any(|other| {
			let (base, first) = (Rc::clone(&case.base), Rc::clone(other));
			let other: Style = Rc::new(move |div| first(base(div)));
			let (styled, first) = (Rc::clone(&case.styled), Rc::clone(&other));
			let both: Style = Rc::new(move |div| styled(first(div)));
			!probe.sends(&other, &both).is_empty()
		});
		if overrides {
			effective.insert(case.name);
		} else {
			no_effect.insert(case.name);
		}
	}

	let listed = listed();
	let unlisted: Vec<&str> = no_effect
		.iter()
		.filter(|name| !listed.iter().any(|entry| lists(entry, name)))
		.copied()
		.collect();
	let wrongly_listed: Vec<&str> = listed
		.iter()
		.filter(|entry| {
			effective.iter().any(|name| lists(entry, name))
				|| !no_effect.iter().any(|name| lists(entry, name))
		})
		.copied()
		.collect();
	assert_eq!(
		(unlisted, wrongly_listed),
		(Vec::new(), Vec::new()),
		"the styles that send the host nothing, but are not in the crate docs' list of styles with \
		 no effect, and the entries of that list that send something or name no style"
	);
}
