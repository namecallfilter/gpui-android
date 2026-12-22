//! A text that listens for its layout has the host report it, and its listener is told of it in the
//! bytes of the text it was for. A layout, of a text on screen or of one that is only measured, maps
//! the text's bytes to where they are and back. The test host's letters are 0.6 times as wide as they
//! are high, and an emoji is twice as wide.

mod batches;

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, Environment, HostEvent, NodeId, StyledTextExt, TestApp, TextMetrics,
	WindowExt,
};
use gpui::prelude::*;
use gpui::{
	AnyWindowHandle, Bounds, Entity, FontWeight, HighlightStyle, SharedString, StyledText,
	TextLayout, TextOverflow, TextStyle, WhiteSpace, Window, WindowOptions, div, point, px, red,
	size,
};

const TEXT: NodeId = NodeId(1);

type Told = Rc<RefCell<Vec<(SharedString, TextMetrics)>>>;

struct Note {
	text: SharedString,
	listens: bool,
	told: Told,
}

impl Render for Note {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let text = StyledText::new(self.text.clone());
		div().child(if self.listens {
			let (told, of) = (Rc::clone(&self.told), self.text.clone());
			text.on_text_layout(move |metrics, _, _| told.borrow_mut().push((of.clone(), *metrics)))
		} else {
			text
		})
	}
}

fn open(app: &mut TestApp, text: &'static str, listens: bool) -> (Entity<Note>, Told) {
	let told = Told::default();
	let note = app.update(|cx| {
		let note = cx.new(|_| Note {
			text: text.into(),
			listens,
			told: Rc::clone(&told),
		});
		let root = note.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		note
	});
	(note, told)
}

#[test]
fn only_a_text_with_a_layout_listener_has_its_layout_reported() {
	let mut app = TestApp::new();
	open(&mut app, "Hello", true);
	assert!(format!("{:?}", batches(&mut app)).contains("ReportsTextLayout(true)"));

	let mut app = TestApp::new();
	let (note, _) = open(&mut app, "Hello", false);
	assert!(!format!("{:?}", batches(&mut app)).contains("ReportsTextLayout"));
	app.update(|cx| {
		note.update(cx, |note, cx| {
			note.listens = true;
			cx.notify();
		});
	});
	assert!(format!("{:?}", batches(&mut app)).contains("ReportsTextLayout(true)"));
}

#[test]
fn a_text_is_told_its_layout_in_its_bytes() {
	let mut app = TestApp::new();
	let (_, told) = open(&mut app, "Grüße 👋 an alle", true);
	app.take_batches();

	// The wave is two UTF-16 code units and four bytes, and each of ü and ß is two bytes.
	app.text_laid_out(TEXT, size(px(80.5), px(48.)), 2, 8, true);
	let told = told.borrow();
	let [(_, metrics)] = told.as_slice() else {
		panic!("the text was told once, and not {told:?}");
	};
	assert_eq!(metrics.size, size(px(80.5), px(48.)));
	assert_eq!(metrics.line_count, 2);
	assert_eq!(metrics.visible_end, "Grüße 👋".len());
	assert!(metrics.truncated);
}

#[test]
fn a_report_of_what_the_host_still_shows_reaches_the_listener_of_that_render() {
	let mut app = TestApp::new();
	let (note, told) = open(&mut app, "Before", true);
	app.hold_acknowledgements();
	app.update(|cx| {
		note.update(cx, |note, cx| {
			note.text = "After".into();
			cx.notify();
		});
	});

	app.text_laid_out(TEXT, size(px(40.), px(24.)), 1, 6, false);
	app.send(HostEvent::Applied {
		attachment: AttachmentId(1),
		seq: BatchSeq(2),
	});
	app.text_laid_out(TEXT, size(px(30.), px(24.)), 1, 5, false);
	let texts: Vec<_> = told
		.borrow()
		.iter()
		.map(|(text, metrics)| (text.to_string(), metrics.visible_end))
		.collect();
	assert_eq!(texts, [("Before".to_owned(), 6), ("After".to_owned(), 5)]);
}

/// Letters 6 px wide in lines 20 px high.
fn small() -> TextStyle {
	TextStyle {
		font_size: px(10.).into(),
		line_height: px(20.).into(),
		..TextStyle::default()
	}
}

fn measured(text: &'static str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
	let mut app = TestApp::new();
	open(&mut app, "", false);
	app.update(|cx| {
		let window: AnyWindowHandle = cx.windows()[0];
		window
			.update(cx, |_, window, _| {
				window.measure_text(text, style, max_width.map(px))
			})
			.expect("the window is open")
	})
}

fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui::Pixels> {
	Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

#[test]
fn a_text_is_measured_in_the_lines_that_the_room_holds() {
	let layout = measured("one two three", &small(), Some(48.));
	let metrics = layout.metrics();
	assert_eq!(metrics.size, size(px(42.), px(40.)));
	assert_eq!(metrics.line_count, 2);
	assert_eq!(metrics.visible_end, 13);
	assert!(!metrics.truncated);
	assert_eq!(layout.bounds(), bounds(0., 0., 42., 40.));
	assert_eq!(layout.line_height(), px(20.));
	assert_eq!(layout.wrapped_text(), "one two \nthree");
	let lines: Vec<_> = layout
		.lines()
		.into_iter()
		.map(|line| (line.range, line.bounds))
		.collect();
	assert_eq!(lines, [
		(0..8, bounds(0., 0., 42., 20.)),
		(8..13, bounds(0., 20., 30., 20.)),
	]);

	let unbroken = measured("one two three", &small(), None).metrics();
	assert_eq!(unbroken.size, size(px(78.), px(20.)));
}

#[test]
fn a_layout_maps_positions_to_characters_and_back() {
	let layout = measured("one two three", &small(), Some(48.));
	assert_eq!(layout.index_for_position(point(px(13.), px(5.))), Ok(2));
	assert_eq!(layout.index_for_position(point(px(1.), px(25.))), Ok(8));
	assert_eq!(layout.index_for_position(point(px(90.), px(5.))), Err(7));
	assert_eq!(layout.index_for_position(point(px(-9.), px(25.))), Err(8));
	assert_eq!(layout.index_for_position(point(px(1.), px(-1.))), Err(0));
	assert_eq!(layout.index_for_position(point(px(1.), px(99.))), Err(13));

	assert_eq!(layout.position_for_index(2), Some(point(px(12.), px(0.))));
	assert_eq!(layout.position_for_index(8), Some(point(px(0.), px(20.))));
	assert_eq!(layout.position_for_index(13), Some(point(px(30.), px(20.))));
	assert_eq!(layout.bounds_for_range(5..10), [
		bounds(30., 0., 12., 20.),
		bounds(0., 20., 12., 20.),
	]);
	assert_eq!(layout.bounds_for_range(4..4), []);
}

#[test]
fn a_layout_counts_a_text_in_its_bytes() {
	// The wave is four bytes after a letter of one byte and one of two.
	let layout = measured("aß👋b", &small(), None);
	assert_eq!(layout.index_for_position(point(px(20.), px(5.))), Ok(3));
	assert_eq!(layout.position_for_index(7), Some(point(px(24.), px(0.))));
	assert_eq!(layout.bounds_for_range(3..7), [bounds(12., 0., 12., 20.)]);
}

#[test]
fn a_text_that_is_cut_is_measured_up_to_its_ellipsis() {
	let cut = TextStyle {
		white_space: WhiteSpace::Nowrap,
		text_overflow: Some(TextOverflow::Truncate("...".into())),
		..small()
	};
	let layout = measured("one two three", &cut, Some(48.));
	let metrics = layout.metrics();
	assert!(metrics.truncated);
	assert_eq!(metrics.visible_end, 5);
	assert_eq!(layout.wrapped_text(), "one t");
	assert_eq!(layout.position_for_index(4), Some(point(px(24.), px(0.))));
	assert_eq!(layout.position_for_index(9), None);
	assert_eq!(layout.bounds_for_range(4..13), [bounds(24., 0., 6., 20.)]);
}

/// A text that keeps the layout of its last render.
struct Kept {
	text: SharedString,
	highlight: (Range<usize>, HighlightStyle),
	layout: Option<TextLayout>,
}

impl Render for Kept {
	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
		let text = StyledText::new(self.text.clone()).with_highlights([self.highlight.clone()]);
		self.layout = Some(text.layout().clone());
		div().text_size(px(10.)).line_height(px(20.)).child(text)
	}
}

fn keep(app: &mut TestApp) -> Entity<Kept> {
	app.update(|cx| {
		let kept = cx.new(|_| Kept {
			text: "one two three".into(),
			highlight: (0..0, HighlightStyle::default()),
			layout: None,
		});
		let root = kept.clone();
		cx.open_window(WindowOptions::default(), |_, _| root)
			.expect("the app has no window yet");
		kept
	})
}

fn layout(app: &mut TestApp, kept: &Entity<Kept>) -> TextLayout {
	let layout = app.update(|cx| kept.read(cx).layout.clone());
	layout.expect("the text is rendered")
}

fn show(app: &mut TestApp, kept: &Entity<Kept>, text: &'static str) {
	app.update(|cx| {
		kept.update(cx, |kept, cx| {
			kept.text = text.into();
			cx.notify();
		});
	});
}

fn highlight(
	app: &mut TestApp, kept: &Entity<Kept>, range: Range<usize>, highlight: HighlightStyle,
) {
	app.update(|cx| {
		kept.update(cx, |kept, cx| {
			kept.highlight = (range, highlight);
			cx.notify();
		});
	});
}

#[test]
fn a_text_on_screen_has_a_layout_once_the_host_reports_it() {
	let mut app = TestApp::new();
	let kept = keep(&mut app);
	let sent = format!("{:?}", batches(&mut app));
	assert!(sent.contains("ReportsTextLayout(true)"), "{sent}");
	assert!(sent.contains("ReportsLayoutInWindow(true)"), "{sent}");

	let first = layout(&mut app, &kept);
	assert_eq!(first.len(), 13);
	assert_eq!(first.metrics(), TextMetrics::default());
	assert_eq!(first.index_for_position(point(px(1.), px(1.))), Err(0));
	assert_eq!(first.position_for_index(0), None);

	app.text_laid_out(TEXT, size(px(42.), px(40.)), 2, 13, false);
	assert_eq!(first.metrics().line_count, 2);
	assert_eq!(first.wrapped_text(), "one two \nthree");
	assert_eq!(first.position_for_index(9), None, "it is not drawn yet");
	assert_eq!(first.lines(), []);
	assert_eq!(first.line_height(), px(0.));

	app.laid_out_in_window(TEXT, bounds(100., 200., 42., 40.));
	assert_eq!(first.bounds(), bounds(100., 200., 42., 40.));
	assert_eq!(first.index_for_position(point(px(107.), px(225.))), Ok(9));
	assert_eq!(first.position_for_index(9), Some(point(px(106.), px(220.))));

	// Drawn at twice its size.
	app.laid_out_in_window(TEXT, bounds(100., 200., 84., 80.));
	assert_eq!(first.line_height(), px(40.));
	assert_eq!(first.index_for_position(point(px(113.), px(250.))), Ok(9));
	assert_eq!(first.bounds_for_range(8..9), [bounds(100., 240., 12., 40.)]);
}

#[test]
fn a_layout_is_of_the_text_that_it_was_made_for() {
	let mut app = TestApp::new();
	let kept = keep(&mut app);
	app.text_laid_out(TEXT, size(px(78.), px(20.)), 1, 13, false);
	app.laid_out_in_window(TEXT, bounds(0., 0., 78., 20.));
	let first = layout(&mut app, &kept);

	show(&mut app, &kept, "four");
	let other = layout(&mut app, &kept);
	assert_eq!(other.metrics(), TextMetrics::default());
	assert_eq!(first.position_for_index(12), Some(point(px(72.), px(0.))));

	app.text_laid_out(TEXT, size(px(24.), px(20.)), 1, 4, false);
	assert_eq!(other.position_for_index(4), Some(point(px(24.), px(0.))));
	assert_eq!(
		other.line_height(),
		px(20.),
		"it was last drawn in its own size"
	);
	assert_eq!(first.metrics().visible_end, 13);
}

#[test]
fn a_render_that_moves_no_letter_keeps_the_layout() {
	let mut app = TestApp::new();
	let kept = keep(&mut app);
	app.text_laid_out(TEXT, size(px(78.), px(20.)), 1, 13, false);
	app.laid_out_in_window(TEXT, bounds(0., 0., 78., 20.));

	let ninth = Some(point(px(54.), px(0.)));
	let on_red = HighlightStyle {
		background_color: Some(red()),
		..HighlightStyle::default()
	};
	highlight(&mut app, &kept, 0..3, on_red.clone());
	assert_eq!(layout(&mut app, &kept).position_for_index(9), ninth);
	highlight(&mut app, &kept, 4..7, on_red);
	assert_eq!(layout(&mut app, &kept).position_for_index(9), ninth);

	let bold = HighlightStyle {
		font_weight: Some(FontWeight::BOLD),
		..HighlightStyle::default()
	};
	highlight(&mut app, &kept, 4..7, bold);
	assert_eq!(layout(&mut app, &kept).position_for_index(9), None);
}

#[test]
fn a_layout_follows_a_host_that_lays_its_text_out_in_other_lines() {
	let mut app = TestApp::new();
	let kept = keep(&mut app);
	app.text_laid_out(TEXT, size(px(78.), px(20.)), 1, 13, false);
	app.laid_out_in_window(TEXT, bounds(0., 0., 78., 20.));
	let layout = layout(&mut app, &kept);
	assert_eq!(layout.lines().len(), 1);

	// The letters are twice as large before the host has reported that it laid the text out anew.
	let mut environment = Environment::default();
	environment.font_scale = 2.;
	app.environment_changed(environment);
	assert_eq!(layout.position_for_index(8), Some(point(px(0.), px(80.))));
	assert_eq!(layout.lines().len(), 3);
	assert_eq!(layout.bounds_for_range(9..10), [bounds(12., 80., 12., 40.)]);
}
