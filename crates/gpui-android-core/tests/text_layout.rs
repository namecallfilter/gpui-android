//! A text that listens for its layout has the host report it, and its listener is told of it in the
//! bytes of the text it was for.

mod batches;

use std::cell::RefCell;
use std::rc::Rc;

use batches::batches;
use gpui::android::{
	AttachmentId, BatchSeq, HostEvent, NodeId, StyledTextExt, TestApp, TextMetrics,
};
use gpui::prelude::*;
use gpui::{Entity, SharedString, StyledText, Window, WindowOptions, div, px, size};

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
