//! The text style a text resolves to reaches the host as the props of its node, the runs of a
//! styled text as what each has of another style, its inline images as runs that have them, and
//! whether it is selectable and the actions of its selection menu.

mod batches;
mod support;

use std::path::Path;
use std::sync::Arc;

use gpui::android::{
	Brush, FontVariations, Hyphens, ImageLayer, InlineAlignment, InlineImage, LineBreak,
	RadialShape, RadialSize, SelectionConfig, StyledExt, StyledTextExt, TestApp, TextDirection,
	TextShadow, TileMode,
};
use gpui::prelude::*;
use gpui::{
	Anchor, AnyElement, FontFeatures, FontStyle, FontWeight, HighlightStyle, ObjectFit,
	StrikethroughStyle, StyledText, TextOverflow, TextStyle, UnderlineStyle, black, div, font,
	green, linear_color_stop, point, px, red, relative, rems, size,
};
use gpui_android_wire::{
	self as wire, AnchorAlign, Batch, Op, Prop, PropChange, Rgba, TextDecoration, TextRun,
};

const RED: Rgba = Rgba(0xff00_00ff);
const GREEN: Rgba = Rgba(0x0080_00ff);
/// The line of [`Styled::underline`] and [`Styled::line_through`].
const UNDERLINE: TextDecoration = TextDecoration {
	thickness: 1.,
	color: None,
	wavy: false,
};

/// Has `check` look at the runs that the one text of `build`'s tree is created with.
fn check_runs(build: fn() -> AnyElement, check: impl FnOnce(&[TextRun<'_>])) {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	let batches = app.take_batches();
	let ops = batches.iter().flat_map(|bytes| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch.ops()
	});
	let mut runs = Vec::new();
	for op in ops {
		let Op::SetProps { props, .. } = op else {
			continue;
		};
		for change in props {
			if let PropChange::Set(Prop::TextRuns(sent)) = change {
				assert!(runs.is_empty(), "the tree has one text with runs");
				runs.extend(sent.iter());
			}
		}
	}
	check(&runs);
}

/// The props that the one text of `build`'s tree is created with.
fn text_props(build: fn() -> AnyElement) -> String {
	let mut app = TestApp::new();
	support::open(&mut app, build);
	let ops = batches::batches(&mut app).concat();
	let mut props = ops.iter().filter(|op| op.contains("Set(Text("));
	let text = props.next().expect("the tree has a text");
	assert_eq!(props.next(), None, "the tree has one text");
	text.clone()
}

#[test]
fn a_text_is_sent_each_part_of_its_style_that_is_not_the_default() {
	let props = text_props(|| {
		div()
			.font_weight(FontWeight::BOLD)
			.italic()
			.font_family("monospace")
			.line_height(relative(1.25))
			.text_center()
			.whitespace_nowrap()
			.line_clamp(3)
			.underline()
			.child("styled")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"styled\")), Set(FontWeight(700.0)), \
		 Set(FontItalic(true)), Set(FontFamily(\"monospace\")), Set(LineHeight(1.25)), \
		 Set(TextAlign(Center)), Set(TextWrap(false)), Set(LineClamp(Some(3))), \
		 Set(Underline(Some(TextDecoration { thickness: 1.0, color: None, wavy: false })))] }"
	);

	let props = text_props(|| {
		div()
			.text_ellipsis()
			.line_through()
			.child("cut")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"cut\")), Set(TextEllipsis(true)), \
		 Set(Strikethrough(Some(TextDecoration { thickness: 1.0, color: None, wavy: false })))] }"
	);
}

#[test]
fn a_text_is_sent_the_thickness_color_and_wave_of_its_underline() {
	let props = text_props(|| {
		div()
			.underline()
			.text_decoration_2()
			.text_decoration_color(red())
			.text_decoration_wavy()
			.child("squiggle")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"squiggle\")), \
		 Set(Underline(Some(TextDecoration { thickness: 2.0, color: Some(Rgba(0xff0000ff)), \
		 wavy: true })))] }"
	);
}

#[test]
fn a_line_of_no_thickness_is_not_sent() {
	let props = text_props(|| {
		div()
			.text_decoration_color(red())
			.child("plain")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"plain\"))] }"
	);
}

#[test]
fn a_text_that_has_runs_has_its_own_lines_in_them() {
	fn underlined() -> AnyElement {
		div()
			.underline()
			.line_through()
			.child(
				StyledText::new("red rest").with_highlights([(0..3, HighlightStyle {
					color: Some(red()),
					..HighlightStyle::default()
				})]),
			)
			.into_any_element()
	}
	let props = text_props(underlined);
	assert!(
		!props.contains("Underline") && !props.contains("Strikethrough"),
		"the text has no line of its own: {props}"
	);
	check_runs(underlined, |runs| {
		assert_eq!(runs, [
			TextRun {
				text_color: Some(RED),
				underline: Some(UNDERLINE),
				strikethrough: Some(UNDERLINE),
				..TextRun::new(0, 3)
			},
			TextRun {
				underline: Some(UNDERLINE),
				strikethrough: Some(UNDERLINE),
				..TextRun::new(3, 8)
			},
		]);
	});
}

#[test]
fn a_text_cut_at_its_start_or_its_middle_is_sent_where_it_is_cut() {
	let start = text_props(|| div().text_ellipsis_start().child("path").into_any_element());
	assert_eq!(
		start,
		"SetProps { node: NodeId(1), props: [Set(Text(\"path\")), Set(TextEllipsis(true)), \
		 Set(EllipsisPlace(Start))] }"
	);

	let middle = text_props(|| {
		div()
			.text_ellipsis_middle()
			.child("file")
			.into_any_element()
	});
	assert_eq!(
		middle,
		"SetProps { node: NodeId(1), props: [Set(Text(\"file\")), Set(TextEllipsis(true)), \
		 Set(EllipsisPlace(Middle))] }"
	);
}

#[test]
fn a_text_is_sent_the_ellipsis_it_is_cut_with_unless_it_is_the_hosts_own() {
	fn cut(overflow: TextOverflow) -> AnyElement {
		div()
			.text_overflow(overflow)
			.child("path")
			.into_any_element()
	}
	assert_eq!(
		text_props(|| cut(TextOverflow::Truncate("…".into()))),
		"SetProps { node: NodeId(1), props: [Set(Text(\"path\")), Set(TextEllipsis(true))] }"
	);
	assert_eq!(
		text_props(|| cut(TextOverflow::Truncate(" more".into()))),
		"SetProps { node: NodeId(1), props: [Set(Text(\"path\")), Set(TextEllipsis(true)), \
		 Set(EllipsisText(\" more\"))] }"
	);
	assert_eq!(
		text_props(|| cut(TextOverflow::Truncate("".into()))),
		"SetProps { node: NodeId(1), props: [Set(Text(\"path\")), Set(TextEllipsis(true)), \
		 Set(EllipsisText(\"\"))] }"
	);
	assert_eq!(
		text_props(|| cut(TextOverflow::TruncateStart("../".into()))),
		"SetProps { node: NodeId(1), props: [Set(Text(\"path\")), Set(TextEllipsis(true)), \
		 Set(EllipsisPlace(Start)), Set(EllipsisText(\"../\"))] }"
	);
}

#[test]
fn font_features_and_variations_are_sent_as_css_writes_them() {
	let props = text_props(|| {
		let features = FontFeatures(Arc::new(vec![("tnum".into(), 1), ("liga".into(), 0)]));
		div()
			.font_features(features)
			.font_variations(FontVariations::new([("wdth", 75.), ("opsz", 12.5)]))
			.child("12:30")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"12:30\")), \
		 Set(FontFeatureSettings(\"'tnum' 1, 'liga' 0\")), \
		 Set(FontVariationSettings(\"'wdth' 75, 'opsz' 12.5\"))] }"
	);
}

#[test]
#[should_panic(expected = "the font weight gives the `wght` axis")]
fn a_font_variation_of_the_weight_is_refused() {
	let _ = FontVariations::new([("wght", 700.)]);
}

#[test]
fn text_aligned_to_the_right_is_sent_as_aligned_to_its_end() {
	let props = text_props(|| div().text_right().child("right").into_any_element());
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"right\")), Set(TextAlign(End))] }"
	);
}

#[test]
fn a_text_is_sent_how_its_paragraphs_are_read_filled_and_broken() {
	let props = text_props(|| {
		div()
			.text_justify()
			.text_direction(TextDirection::RightToLeft)
			.hyphens(Hyphens::Auto)
			.line_break(LineBreak::Balanced)
			.child("paragraph")
			.into_any_element()
	});
	for prop in [
		"Set(TextAlign(Justify))",
		"Set(TextDirection(RightToLeft))",
		"Set(TextHyphens(true))",
		"Set(TextLineBreak(Balanced))",
	] {
		assert!(props.contains(prop), "{prop} is not in {props}");
	}
}

#[test]
fn a_line_height_is_sent_as_a_multiple_of_the_text_size() {
	let pixels = text_props(|| {
		div()
			.text_size(px(20.))
			.line_height(px(30.))
			.child("pixels")
			.into_any_element()
	});
	assert_eq!(
		pixels,
		"SetProps { node: NodeId(1), props: [Set(Text(\"pixels\")), Set(TextSize(20.0)), \
		 Set(LineHeight(1.5))] }"
	);

	let rems = text_props(|| div().line_height(rems(2.)).child("rems").into_any_element());
	assert_eq!(
		rems,
		"SetProps { node: NodeId(1), props: [Set(Text(\"rems\")), Set(LineHeight(2.0))] }"
	);
}

#[test]
fn a_letter_spacing_is_sent_as_a_multiple_of_the_text_size() {
	let pixels = text_props(|| {
		div()
			.text_size(px(20.))
			.letter_spacing(px(1.))
			.child("pixels")
			.into_any_element()
	});
	assert_eq!(
		pixels,
		"SetProps { node: NodeId(1), props: [Set(Text(\"pixels\")), Set(TextSize(20.0)), \
		 Set(LetterSpacing(0.05))] }"
	);

	let fraction = text_props(|| {
		div()
			.letter_spacing(relative(0.25))
			.child(div().text_size(px(20.)).child("inherited"))
			.into_any_element()
	});
	assert_eq!(
		fraction,
		"SetProps { node: NodeId(2), props: [Set(Text(\"inherited\")), Set(TextSize(20.0)), \
		 Set(LetterSpacing(0.25))] }"
	);
}

#[test]
fn text_of_no_size_has_lines_of_no_height_and_no_space_between_letters() {
	let props = text_props(|| {
		div()
			.text_size(px(0.))
			.line_height(px(30.))
			.letter_spacing(px(2.))
			.child("unseen")
			.into_any_element()
	});
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"unseen\")), Set(TextSize(0.0)), \
		 Set(LineHeight(0.0))] }"
	);
}

#[test]
fn a_line_clamp_is_at_most_what_a_host_can_count() {
	let props = text_props(|| div().line_clamp(usize::MAX).child("all").into_any_element());
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"all\")), Set(LineClamp(Some(2147483647)))] }"
	);
}

#[test]
fn a_text_whose_style_changes_is_sent_what_changed() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		div()
			.italic()
			.underline()
			.child("changing")
			.into_any_element()
	});
	app.take_batches();

	support::show(&mut app, &screen, || {
		div()
			.font_weight(FontWeight::BOLD)
			.underline()
			.child("changing")
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(1), props: [Set(FontWeight(700.0)), Reset(FontItalic)] }"
	]]);
}

#[test]
fn text_with_a_background_is_sent_it() {
	let props = text_props(|| div().text_bg(red()).child("marked").into_any_element());
	assert_eq!(
		props,
		"SetProps { node: NodeId(1), props: [Set(Text(\"marked\")), \
		 Set(TextBackground(Rgba(0xff0000ff)))] }"
	);
}

#[test]
fn a_run_is_sent_with_what_it_has_of_another_style_than_its_text() {
	check_runs(
		|| {
			let own = TextStyle::default();
			let runs = vec![
				own.to_run(4),
				gpui::TextRun {
					font: font("monospace").bold().italic(),
					..own.to_run(5)
				},
				gpui::TextRun {
					color: red(),
					background_color: Some(green()),
					underline: Some(UnderlineStyle {
						thickness: px(2.),
						color: Some(green()),
						wavy: true,
					}),
					strikethrough: Some(StrikethroughStyle {
						thickness: px(0.5),
						color: None,
					}),
					..own.to_run(3)
				},
			];
			StyledText::new("own code red")
				.with_runs(runs)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_weight: Some(700.),
					font_italic: Some(true),
					font_family: Some("monospace"),
					..TextRun::new(4, 9)
				},
				TextRun {
					text_color: Some(RED),
					text_background: Some(GREEN),
					underline: Some(TextDecoration {
						thickness: 2.,
						color: Some(GREEN),
						wavy: true,
					}),
					strikethrough: Some(TextDecoration {
						thickness: 0.5,
						color: None,
						wavy: false,
					}),
					..TextRun::new(9, 12)
				},
			]);
		},
	);
}

#[test]
fn a_run_is_sent_its_font_features_size_baseline_shift_and_letter_spacing() {
	check_runs(
		|| {
			let own = TextStyle::default();
			let mut figures = own.to_run(3);
			figures.font.features = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
			let runs = vec![
				own.to_run(1),
				gpui::TextRun {
					font_size: Some(px(10.).into()),
					baseline_shift: Some(px(6.).into()),
					..own.to_run(1)
				},
				own.to_run(1),
				figures,
				gpui::TextRun {
					font_size: Some(px(20.).into()),
					letter_spacing: Some(px(2.).into()),
					..own.to_run(4)
				},
			];
			StyledText::new("x2 123 big")
				.with_runs(runs)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					text_size: Some(10.),
					baseline_shift: Some(6.),
					..TextRun::new(1, 2)
				},
				TextRun {
					font_features: Some("'tnum' 1"),
					..TextRun::new(3, 6)
				},
				TextRun {
					text_size: Some(20.),
					letter_spacing: Some(0.1),
					..TextRun::new(6, 10)
				},
			]);
		},
	);
}

#[test]
fn a_highlight_gives_its_run_its_size_baseline_shift_and_letter_spacing() {
	check_runs(
		|| {
			let subscript = HighlightStyle {
				font_size: Some(px(12.).into()),
				baseline_shift: Some(px(-3.).into()),
				letter_spacing: Some(relative(0.05)),
				..HighlightStyle::default()
			};
			StyledText::new("H2O")
				.with_highlights([(1..2, subscript)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				text_size: Some(12.),
				baseline_shift: Some(-3.),
				letter_spacing: Some(0.05),
				..TextRun::new(1, 2)
			}]);
		},
	);
}

#[test]
fn a_run_of_another_size_keeps_the_spacing_between_letters_of_its_text() {
	check_runs(
		|| {
			let larger = HighlightStyle {
				font_size: Some(px(32.).into()),
				..HighlightStyle::default()
			};
			div()
				.text_size(px(16.))
				.letter_spacing(px(2.))
				.child(StyledText::new("Hi").with_highlights([(1..2, larger)]))
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				text_size: Some(32.),
				letter_spacing: Some(0.0625),
				..TextRun::new(1, 2)
			}]);
		},
	);
}

#[test]
fn a_run_is_compared_with_the_style_its_text_inherits() {
	check_runs(
		|| {
			let plain = TextStyle::default();
			let runs = vec![plain.to_run(5), gpui::TextRun {
				color: red(),
				font: font("sans-serif").bold(),
				underline: Some(UnderlineStyle {
					thickness: px(1.),
					..UnderlineStyle::default()
				}),
				..plain.to_run(5)
			}];
			div()
				.text_color(red())
				.font_weight(FontWeight::BOLD)
				.underline()
				.text_bg(green())
				.child(StyledText::new("plain same").with_runs(runs))
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					text_color: Some(Rgba(0x0000_00ff)),
					text_background: Some(Rgba(0)),
					font_weight: Some(400.),
					..TextRun::new(0, 5)
				},
				TextRun {
					text_background: Some(Rgba(0)),
					underline: Some(UNDERLINE),
					..TextRun::new(5, 10)
				},
			]);
		},
	);
}

#[test]
fn a_highlight_is_a_run_of_the_style_its_text_inherits_with_the_highlight_over_it() {
	check_runs(
		|| {
			let highlights = [
				(0..4, HighlightStyle {
					font_weight: Some(FontWeight::BOLD),
					font_style: Some(FontStyle::Italic),
					..HighlightStyle::default()
				}),
				(9..12, HighlightStyle {
					color: Some(green()),
					font_weight: Some(FontWeight::NORMAL),
					..HighlightStyle::default()
				}),
			];
			div()
				.text_color(red())
				.font_weight(FontWeight::BOLD)
				.child(StyledText::new("bold and not").with_highlights(highlights))
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_italic: Some(true),
					..TextRun::new(0, 4)
				},
				TextRun {
					text_color: Some(GREEN),
					font_weight: Some(400.),
					..TextRun::new(9, 12)
				},
			]);
		},
	);
}

#[test]
fn a_font_family_override_is_over_its_bytes_whatever_the_runs_are() {
	check_runs(
		|| {
			let highlights = [(0..4, HighlightStyle::from(FontWeight::BOLD))];
			StyledText::new("bold and not")
				.with_highlights(highlights)
				.with_font_family_overrides([(2..6, "serif".into()), (9..12, "mono".into())])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_weight: Some(700.),
					..TextRun::new(0, 2)
				},
				TextRun {
					font_weight: Some(700.),
					font_family: Some("serif"),
					..TextRun::new(2, 4)
				},
				TextRun {
					font_family: Some("serif"),
					..TextRun::new(4, 6)
				},
				TextRun {
					font_family: Some("mono"),
					..TextRun::new(9, 12)
				},
			]);
		},
	);
}

#[test]
fn highlights_over_a_default_style_are_runs_of_that_style() {
	check_runs(
		|| {
			let default_style = TextStyle {
				color: red(),
				..TextStyle::default()
			};
			let highlights = [(4..8, HighlightStyle::from(FontWeight::BOLD))];
			StyledText::new("red bold")
				.with_default_highlights(&default_style, highlights)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					text_color: Some(RED),
					..TextRun::new(0, 4)
				},
				TextRun {
					text_color: Some(RED),
					font_weight: Some(700.),
					..TextRun::new(4, 8)
				},
			]);
		},
	);
}

#[test]
fn a_run_is_sent_where_it_is_in_utf16() {
	check_runs(
		|| {
			// Two bytes that are one code unit, four that are two, and one that is one.
			let highlights = [
				(2..6, HighlightStyle::from(FontWeight::BOLD)),
				(6..7, HighlightStyle::from(FontStyle::Italic)),
			];
			StyledText::new("\u{e9}\u{1f600}b")
				.with_highlights(highlights)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_weight: Some(700.),
					..TextRun::new(1, 3)
				},
				TextRun {
					font_italic: Some(true),
					..TextRun::new(3, 4)
				},
			]);
		},
	);
}

#[test]
fn a_styled_text_with_no_runs_is_sent_as_a_string_is() {
	let props = text_props(|| StyledText::new("plain").into_any_element());
	assert_eq!(
		props,
		"SetProps { node: NodeId(0), props: [Set(Text(\"plain\"))] }"
	);
}

#[test]
fn the_runs_of_a_text_are_sent_again_only_when_they_are_others() {
	let bold = || {
		StyledText::new("bold")
			.with_highlights([(0..4, HighlightStyle::from(FontWeight::BOLD))])
			.into_any_element()
	};
	let mut app = TestApp::new();
	let screen = support::open(&mut app, bold);
	app.take_batches();

	support::show(&mut app, &screen, bold);
	assert_eq!(batches::batches(&mut app), [[""; 0]; 0]);

	support::show(&mut app, &screen, || {
		StyledText::new("bold").into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(TextRuns)] }"
	]]);
}

#[test]
#[should_panic(expected = "invalid text run")]
fn runs_that_are_not_as_long_as_their_text_are_refused() {
	let _ = StyledText::new("text").with_runs(vec![TextStyle::default().to_run(3)]);
}

#[test]
#[should_panic(expected = "invalid highlight 2..4")]
fn highlights_that_overlap_are_refused() {
	let _ = StyledText::new("text").with_highlights([
		(0..3, HighlightStyle::from(FontWeight::BOLD)),
		(2..4, HighlightStyle::from(FontStyle::Italic)),
	]);
}

#[test]
#[should_panic(expected = "invalid highlight 2..5")]
fn a_highlight_that_ends_past_its_text_is_refused() {
	let _ =
		StyledText::new("text").with_highlights([(2..5, HighlightStyle::from(FontWeight::BOLD))]);
}

#[test]
#[should_panic(expected = "invalid highlight 1..2")]
fn a_highlight_that_starts_inside_a_character_is_refused() {
	let _ =
		StyledText::new("\u{e9}").with_highlights([(1..2, HighlightStyle::from(FontWeight::BOLD))]);
}

#[test]
fn a_run_with_no_text_is_not_sent() {
	check_runs(
		|| {
			let highlights = [
				(2..2, HighlightStyle::from(FontWeight::BOLD)),
				(2..4, HighlightStyle::from(FontStyle::Italic)),
			];
			StyledText::new("text")
				.with_highlights(highlights)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				font_italic: Some(true),
				..TextRun::new(2, 4)
			}]);
		},
	);
}

const WAVE: &str = "https://example.com/wave.png";

/// The image from [`WAVE`], 20 pixels wide and 16 high.
fn wave() -> InlineImage {
	InlineImage::new(WAVE, size(px(20.), px(16.)))
}

/// A run with the image from [`WAVE`] from `start` to `end`.
fn waving(start: u32, end: u32) -> TextRun<'static> {
	TextRun {
		image: Some(sent(WAVE, 20., 16.)),
		..TextRun::new(start, end)
	}
}

/// An image from `source` that is `width` by `height` dp and has none of the other styles.
fn sent(source: &str, width: f32, height: f32) -> wire::InlineImage<'_> {
	wire::InlineImage {
		source,
		width: Some(width),
		height,
		font_scaled: false,
		background: None,
		overlay: false,
		alignment: wire::InlineAlignment::Center,
		stack: None,
	}
}

#[test]
fn an_inline_image_is_sent_as_a_run_with_where_it_loads_from_and_its_size() {
	check_runs(
		|| {
			StyledText::new("hi :wave: there")
				.with_inline_images([(3..9, wave())])
				.into_any_element()
		},
		|runs| assert_eq!(runs, [waving(3, 9)]),
	);
}

#[test]
fn an_inline_image_is_sent_where_it_is_in_utf16() {
	check_runs(
		|| {
			// Two bytes that are one code unit, and four that are two.
			StyledText::new("\u{e9}\u{1f600}:wave:")
				.with_inline_images([(2..6, wave()), (6..12, wave())])
				.into_any_element()
		},
		|runs| assert_eq!(runs, [waving(1, 3), waving(3, 9)]),
	);
}

#[test]
fn a_run_over_a_part_of_an_inline_image_styles_only_the_text_around_it() {
	check_runs(
		|| {
			let highlights = [
				(1..4, HighlightStyle::from(FontWeight::BOLD)),
				(6..10, HighlightStyle::from(FontStyle::Italic)),
			];
			StyledText::new("ab:wave:cd")
				.with_highlights(highlights)
				.with_inline_images([(2..8, wave())])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_weight: Some(700.),
					..TextRun::new(1, 2)
				},
				waving(2, 8),
				TextRun {
					font_italic: Some(true),
					..TextRun::new(8, 10)
				},
			]);
		},
	);
}

#[test]
fn a_run_over_all_of_an_inline_image_styles_the_text_on_either_side_of_it() {
	check_runs(
		|| {
			let runs = vec![gpui::TextRun {
				color: red(),
				..TextStyle::default().to_run(10)
			}];
			StyledText::new("ab:wave:cd")
				.with_runs(runs)
				.with_inline_images([(2..8, wave())])
				.into_any_element()
		},
		|runs| {
			let red = |start, end| TextRun {
				text_color: Some(RED),
				..TextRun::new(start, end)
			};
			assert_eq!(runs, [red(0, 2), waving(2, 8), red(8, 10)]);
		},
	);
}

#[test]
fn a_run_that_ends_before_an_inline_image_styles_only_its_own_text() {
	check_runs(
		|| {
			StyledText::new("ab:wave:")
				.with_highlights([(0..1, HighlightStyle::from(FontWeight::BOLD))])
				.with_inline_images([(2..8, wave())])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					font_weight: Some(700.),
					..TextRun::new(0, 1)
				},
				waving(2, 8),
			]);
		},
	);
}

#[test]
fn an_inline_image_at_a_path_that_is_not_absolute_is_sent_no_source() {
	check_runs(
		|| {
			let nowhere = InlineImage::new(Path::new("wave.png"), size(px(20.), px(16.)));
			StyledText::new(":wave:")
				.with_inline_images([(0..6, nowhere)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				image: Some(sent("", 20., 16.)),
				..TextRun::new(0, 6)
			}]);
		},
	);
}

#[test]
fn an_inline_image_of_no_size_is_sent_with_its_size() {
	check_runs(
		|| {
			let flat = InlineImage::new(WAVE, size(px(0.), px(0.)));
			StyledText::new(":wave:")
				.with_inline_images([(0..6, flat)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				image: Some(sent(WAVE, 0., 0.)),
				..TextRun::new(0, 6)
			}]);
		},
	);
}

#[test]
fn an_inline_image_as_wide_as_its_ratio_makes_it_is_sent_with_no_width() {
	check_runs(
		|| {
			let wide = InlineImage::with_height(WAVE, px(16.));
			StyledText::new(":wave:")
				.with_inline_images([(0..6, wide)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [TextRun {
				image: Some(wire::InlineImage {
					width: None,
					..sent(WAVE, 0., 16.)
				}),
				..TextRun::new(0, 6)
			}]);
		},
	);
}

#[test]
fn an_inline_image_is_sent_with_its_scaling_with_the_font_its_background_overlay_and_alignment() {
	check_runs(
		|| {
			let badge = wave().scale_with_font().background(red());
			#[expect(
				deprecated,
				reason = "an overlay is drawn as before until it is removed"
			)]
			let overlay = wave().overlay().align(InlineAlignment::Baseline);
			StyledText::new(":wave::zw:")
				.with_inline_images([(0..6, badge), (6..10, overlay)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					image: Some(wire::InlineImage {
						font_scaled: true,
						background: Some(RED),
						..sent(WAVE, 20., 16.)
					}),
					..TextRun::new(0, 6)
				},
				TextRun {
					image: Some(wire::InlineImage {
						overlay: true,
						alignment: InlineAlignment::Baseline,
						..sent(WAVE, 20., 16.)
					}),
					..TextRun::new(6, 10)
				},
			]);
		},
	);
}

#[test]
fn the_layers_of_an_inline_image_are_sent_with_it_each_with_its_size_background_and_place() {
	const DOT: &str = "https://example.com/dot.png";
	check_runs(
		|| {
			let layered = wave()
				.layer(ImageLayer::new(DOT, size(px(8.), px(6.))).background(red()))
				.layer(
					ImageLayer::with_height(WAVE, px(10.))
						.anchor(Anchor::TopRight)
						.offset(point(px(3.), px(-4.))),
				);
			let fitted = wave()
				.layer(ImageLayer::new(DOT, size(px(8.), px(8.))).anchor(Anchor::LeftCenter))
				.fit_layers();
			let nothing_to_fit = wave().fit_layers();
			StyledText::new(":a::b::c:")
				.with_inline_images([(0..3, layered), (3..6, fitted), (6..9, nothing_to_fit)])
				.into_any_element()
		},
		|runs| {
			let layer = |source, width, height| wire::ImageLayer {
				source,
				width,
				height,
				background: None,
				across: AnchorAlign::Center,
				down: AnchorAlign::Center,
				offset_x: 0.,
				offset_y: 0.,
			};
			let mut layered = wire::ImageLayersBuf::default();
			layered.push(&wire::ImageLayer {
				background: Some(RED),
				..layer(DOT, Some(8.), 6.)
			});
			layered.push(&wire::ImageLayer {
				across: AnchorAlign::End,
				down: AnchorAlign::Start,
				offset_x: 3.,
				offset_y: -4.,
				..layer(WAVE, None, 10.)
			});
			let mut fitted = wire::ImageLayersBuf::default();
			fitted.push(&wire::ImageLayer {
				across: AnchorAlign::Start,
				..layer(DOT, Some(8.), 8.)
			});
			let stacks: Vec<_> = runs
				.iter()
				.map(|run| run.image.expect("each run is an image").stack)
				.collect();
			assert_eq!(stacks, [
				Some(wire::ImageStack {
					layers: layered.as_records(),
					fitted: false,
				}),
				Some(wire::ImageStack {
					layers: fitted.as_records(),
					fitted: true,
				}),
				None
			]);
		},
	);
}

#[test]
#[should_panic(expected = "invalid image layer offset")]
fn a_layer_is_not_moved_by_what_is_not_a_number() {
	let _ = ImageLayer::new(WAVE, size(px(8.), px(8.))).offset(point(px(f32::NAN), px(0.)));
}

#[test]
#[should_panic(expected = "invalid inline image size")]
fn an_inline_image_as_wide_as_its_ratio_makes_it_of_a_negative_height_is_refused() {
	let _ = InlineImage::with_height(WAVE, px(-1.));
}

#[test]
#[should_panic(expected = "invalid inline image 1..1")]
fn an_inline_image_with_no_text_is_refused() {
	let _ = StyledText::new("text").with_inline_images([(1..1, wave())]);
}

#[test]
#[should_panic(expected = "invalid inline image size")]
fn an_inline_image_that_is_not_a_number_of_pixels_wide_is_refused() {
	let _ = InlineImage::new(WAVE, size(px(f32::NAN), px(16.)));
}

#[test]
#[should_panic(expected = "invalid inline image size")]
fn an_inline_image_that_is_infinitely_high_is_refused() {
	let _ = InlineImage::new(WAVE, size(px(20.), px(f32::INFINITY)));
}

#[test]
#[should_panic(expected = "invalid inline image size")]
fn an_inline_image_of_a_negative_height_is_refused() {
	let _ = InlineImage::new(WAVE, size(px(20.), px(-1.)));
}

#[test]
#[should_panic(expected = "invalid inline image 2..4")]
fn inline_images_that_overlap_are_refused() {
	let _ = StyledText::new("text").with_inline_images([(0..3, wave()), (2..4, wave())]);
}

#[test]
#[should_panic(expected = "invalid inline image 2..5")]
fn an_inline_image_that_ends_past_its_text_is_refused() {
	let _ = StyledText::new("text").with_inline_images([(2..5, wave())]);
}

#[test]
#[should_panic(expected = "invalid inline image 0..1")]
fn an_inline_image_that_ends_inside_a_character_is_refused() {
	let _ = StyledText::new("\u{e9}").with_inline_images([(0..1, wave())]);
}

/// A highlight whose letters are filled with `brush`.
fn brushed(brush: Brush) -> HighlightStyle {
	HighlightStyle {
		brush: Some(brush),
		..HighlightStyle::default()
	}
}

/// From red at the start of a gradient to green at its end.
fn red_to_green() -> [gpui::LinearColorStop; 2] {
	[linear_color_stop(red(), 0.), linear_color_stop(green(), 1.)]
}

/// [`red_to_green`] as a run sends it.
fn red_to_green_sent() -> wire::ColorStopsBuf {
	let mut stops = wire::ColorStopsBuf::default();
	stops.push(&wire::ColorStop { at: 0., color: RED });
	stops.push(&wire::ColorStop {
		at: 1.,
		color: GREEN,
	});
	stops
}

/// A gradient through `stops` that `tile` repeats or not, as a run sends it, over the run's box.
fn gradient_sent(tile: wire::TileMode, stops: &wire::ColorStopsBuf) -> wire::BrushGradient<'_> {
	wire::BrushGradient {
		tile,
		stops: stops.as_records(),
		offsets: wire::StopOffsets::NONE,
		area: None,
	}
}

/// The image at `source`, as a run sends it, covering the run's box.
fn image_sent(source: &str) -> wire::Brush<'_> {
	wire::Brush::Image {
		image: wire::BrushImage {
			fit: wire::ObjectFit::Cover,
			tile: wire::TileMode::Clamp,
			opacity: 1.,
		},
		source,
		area: None,
	}
}

#[test]
fn a_highlight_is_sent_its_brush_and_its_shadows_as_its_run_has_them() {
	check_runs(
		|| {
			let highlight = HighlightStyle {
				shadows: vec![
					TextShadow {
						color: red(),
						offset: point(px(1.), px(2.)),
						blur_radius: px(3.),
					},
					TextShadow {
						color: green(),
						..TextShadow::default()
					},
				],
				..brushed(Brush::linear_gradient(90., red_to_green()).repeating())
			};
			StyledText::new("painted plain")
				.with_highlights([(0..7, highlight)])
				.into_any_element()
		},
		|runs| {
			let stops = red_to_green_sent();
			let mut shadows = wire::TextShadowsBuf::default();
			shadows.push(&wire::TextShadow {
				color: RED,
				offset_x: 1.,
				offset_y: 2.,
				blur: 3.,
			});
			shadows.push(&wire::TextShadow {
				color: GREEN,
				offset_x: 0.,
				offset_y: 0.,
				blur: 0.,
			});
			assert_eq!(runs, [TextRun {
				brush: Some(wire::Brush::Linear {
					angle: 90.,
					gradient: gradient_sent(wire::TileMode::Repeat, &stops),
				}),
				shadows: shadows.as_records(),
				..TextRun::new(0, 7)
			}]);
		},
	);
}

#[test]
fn a_solid_brush_is_sent_as_the_color_of_its_run_and_fades_out_with_it() {
	check_runs(
		|| {
			let faded = HighlightStyle {
				fade_out: Some(0.5),
				..brushed(Brush::from(red()))
			};
			StyledText::new("red faded")
				.with_highlights([(0..3, brushed(Brush::from(red()))), (4..9, faded)])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					text_color: Some(RED),
					..TextRun::new(0, 3)
				},
				TextRun {
					text_color: Some(Rgba(0xff00_0080)),
					..TextRun::new(4, 9)
				},
			]);
		},
	);
}

#[test]
fn a_radial_brush_is_sent_its_center_and_radius_and_an_image_brush_where_it_loads_from() {
	check_runs(
		|| {
			let radial = Brush::radial_gradient(point(0.25, 0.75), 0.5, red_to_green());
			let highlights = [
				(0..3, brushed(radial)),
				(4..7, brushed(Brush::image(WAVE))),
				(8..11, brushed(Brush::image(Path::new("wave.png")))),
			];
			StyledText::new("one two six")
				.with_highlights(highlights)
				.into_any_element()
		},
		|runs| {
			let stops = red_to_green_sent();
			assert_eq!(runs, [
				TextRun {
					brush: Some(wire::Brush::Radial {
						circle: wire::BrushCircle {
							center_x: 0.25,
							center_y: 0.75,
							radius: 0.5,
							shape: wire::RadialShape::Circle,
							size: wire::RadialSize::Box,
						},
						gradient: gradient_sent(wire::TileMode::Clamp, &stops),
					}),
					..TextRun::new(0, 3)
				},
				TextRun {
					brush: Some(image_sent(WAVE)),
					..TextRun::new(4, 7)
				},
				TextRun {
					brush: Some(image_sent("")),
					..TextRun::new(8, 11)
				},
			]);
		},
	);
}

#[test]
fn a_brush_of_a_box_of_its_own_is_sent_it_in_the_texts_coordinates_with_its_fit_and_its_tile() {
	check_runs(
		|| {
			let line = gpui::bounds(point(px(0.), px(0.)), size(px(120.), px(20.)));
			let gradient = Brush::linear_gradient(90., red_to_green())
				.tile(TileMode::Decal)
				.relative_to(line);
			let image = Brush::image(WAVE)
				.fit(ObjectFit::Contain)
				.tile(TileMode::Clamp)
				.opacity(0.5);
			StyledText::new("one two")
				.with_highlights([(0..3, brushed(gradient)), (4..7, brushed(image))])
				.into_any_element()
		},
		|runs| {
			let stops = red_to_green_sent();
			assert_eq!(runs, [
				TextRun {
					brush: Some(wire::Brush::Linear {
						angle: 90.,
						gradient: wire::BrushGradient {
							area: Some(wire::BrushArea {
								x: 0.,
								y: 0.,
								width: 120.,
								height: 20.,
							}),
							..gradient_sent(wire::TileMode::Decal, &stops)
						},
					}),
					..TextRun::new(0, 3)
				},
				TextRun {
					brush: Some(wire::Brush::Image {
						image: wire::BrushImage {
							fit: wire::ObjectFit::Contain,
							tile: wire::TileMode::Clamp,
							opacity: 0.5,
						},
						source: WAVE,
						area: None,
					}),
					..TextRun::new(4, 7)
				},
			]);
		},
	);
}

#[test]
fn a_text_with_a_brush_is_sent_it_and_its_background_and_no_runs() {
	let props = text_props(|| {
		div()
			.text_bg(red())
			.text_brush(Brush::image(WAVE).opacity(0.5))
			.child("filled")
			.into_any_element()
	});
	let brush = format!(
		"Set(TextBrush(Some(Image {{ image: BrushImage {{ fit: Cover, tile: Clamp, opacity: 0.5 }}, \
		 source: {WAVE:?}, area: None }})))"
	);
	assert!(props.contains(&brush), "{props}");
	assert!(
		props.contains("Set(TextBackground(Rgba(0xff0000ff)))"),
		"{props}"
	);
	assert!(!props.contains("TextRuns"), "{props}");
}

#[test]
fn a_part_of_a_text_with_a_brush_is_sent_a_brush_unless_it_is_filled_with_the_texts() {
	check_runs(
		|| {
			let faded = HighlightStyle {
				fade_out: Some(0.5),
				..HighlightStyle::default()
			};
			div()
				.text_brush(Brush::linear_gradient(90., red_to_green()))
				.child(
					StyledText::new("all color faded image bold").with_highlights([
						(4..9, HighlightStyle::color(black())),
						(10..15, faded),
						(16..21, brushed(Brush::image(WAVE))),
						(22..26, FontWeight::BOLD.into()),
					]),
				)
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					brush: Some(wire::Brush::Solid(Rgba(0x0000_00ff))),
					..TextRun::new(4, 9)
				},
				TextRun {
					text_color: Some(Rgba(0x0000_0080)),
					..TextRun::new(10, 15)
				},
				TextRun {
					brush: Some(image_sent(WAVE)),
					..TextRun::new(16, 21)
				},
				TextRun {
					font_weight: Some(700.),
					..TextRun::new(22, 26)
				},
			]);
		},
	);
}

#[test]
fn a_brush_over_an_inline_image_is_on_the_text_on_either_side_of_it() {
	check_runs(
		|| {
			StyledText::new("ab :wave: cd")
				.with_highlights([(0..12, brushed(Brush::image(WAVE)))])
				.with_inline_images([(3..9, wave())])
				.into_any_element()
		},
		|runs| {
			assert_eq!(runs, [
				TextRun {
					brush: Some(image_sent(WAVE)),
					..TextRun::new(0, 3)
				},
				waving(3, 9),
				TextRun {
					brush: Some(image_sent(WAVE)),
					..TextRun::new(9, 12)
				},
			]);
		},
	);
}

#[test]
fn a_radial_brush_sends_its_shape_and_size_and_other_brushes_ignore_them() {
	check_runs(
		|| {
			let circle_fc =
				Brush::radial_gradient(point(0.25, 0.5), 1., red_to_green()).farthest_corner();
			let ellipse_box =
				Brush::radial_gradient(point(0.5, 0.5), 0.5, red_to_green()).ellipse();
			let ellipse_fc = Brush::radial_gradient(point(0.75, 0.25), 1., red_to_green())
				.radial_shape(RadialShape::Ellipse)
				.radial_size(RadialSize::FarthestCorner)
				.repeating();
			let linear = Brush::linear_gradient(45., red_to_green())
				.ellipse()
				.farthest_corner();
			StyledText::new("aaa bbb ccc ddd")
				.with_highlights([
					(0..3, brushed(circle_fc)),
					(4..7, brushed(ellipse_box)),
					(8..11, brushed(ellipse_fc)),
					(12..15, brushed(linear)),
				])
				.into_any_element()
		},
		|runs| {
			let stops = red_to_green_sent();
			let circle = |center_x, center_y, radius, shape, size| wire::BrushCircle {
				center_x,
				center_y,
				radius,
				shape,
				size,
			};
			let clamped = gradient_sent(wire::TileMode::Clamp, &stops);
			assert_eq!(runs, [
				TextRun {
					brush: Some(wire::Brush::Radial {
						circle: circle(
							0.25,
							0.5,
							1.,
							wire::RadialShape::Circle,
							wire::RadialSize::FarthestCorner,
						),
						gradient: clamped,
					}),
					..TextRun::new(0, 3)
				},
				TextRun {
					brush: Some(wire::Brush::Radial {
						circle: circle(
							0.5,
							0.5,
							0.5,
							wire::RadialShape::Ellipse,
							wire::RadialSize::Box,
						),
						gradient: clamped,
					}),
					..TextRun::new(4, 7)
				},
				TextRun {
					brush: Some(wire::Brush::Radial {
						circle: circle(
							0.75,
							0.25,
							1.,
							wire::RadialShape::Ellipse,
							wire::RadialSize::FarthestCorner,
						),
						gradient: gradient_sent(wire::TileMode::Repeat, &stops),
					}),
					..TextRun::new(8, 11)
				},
				TextRun {
					brush: Some(wire::Brush::Linear {
						angle: 45.,
						gradient: clamped,
					}),
					..TextRun::new(12, 15)
				},
			]);
		},
	);
}

#[test]
#[should_panic(expected = "a gradient has at least two stops, not 1")]
fn a_gradient_of_one_stop_is_refused() {
	let _ = Brush::linear_gradient(0., [linear_color_stop(red(), 0.)]);
}

#[test]
fn a_selectable_text_is_sent_as_one_until_a_render_makes_it_not() {
	let mut app = TestApp::new();
	let screen = support::open(&mut app, || {
		StyledText::new("Copy me").selectable().into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"Create { node: NodeId(0), kind: Text }",
		"SetProps { node: NodeId(0), props: [Set(Text(\"Copy me\")), Set(Selectable(true))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
	support::show(&mut app, &screen, || {
		StyledText::new("Copy me").into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"SetProps { node: NodeId(0), props: [Reset(Selectable)] }"
	]]);
}

#[test]
fn a_text_with_selection_actions_is_sent_as_selectable_with_their_labels() {
	let mut app = TestApp::new();
	support::open(&mut app, || {
		let actions = SelectionConfig::new()
			.action("Look up", |_, _, _| {})
			.action("Quote", |_, _, _| {});
		StyledText::new("Copy me")
			.selection(actions)
			.into_any_element()
	});
	assert_eq!(batches::batches(&mut app), [[
		"Create { node: NodeId(0), kind: Text }",
		"SetProps { node: NodeId(0), props: [Set(Text(\"Copy me\")), \
		 Set(SelectionActions(\"Look up\\nQuote\")), Set(Selectable(true))] }",
		"SetRoot { node: NodeId(0) }",
	]]);
}

#[test]
#[should_panic(expected = "invalid selection action label")]
fn a_selection_action_label_of_two_lines_is_refused() {
	let _ = SelectionConfig::new().action("Look\nup", |_, _, _| {});
}
