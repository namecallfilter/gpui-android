//! A debug build warns of a turn that keeps the host's events waiting for longer than a frame.

#![cfg(debug_assertions)]

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use gpui::android::TestApp;
use log::{LevelFilter, Log, Metadata, Record};

/// Keeps the message of each warning.
struct Warnings(Mutex<Vec<String>>);

impl Log for Warnings {
	fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
		true
	}

	fn log(&self, record: &Record<'_>) {
		let mut warnings = self.0.lock().expect("no test panics while it logs");
		warnings.push(record.args().to_string());
	}

	fn flush(&self) {}
}

static WARNINGS: Warnings = Warnings(Mutex::new(Vec::new()));

#[test]
fn a_turn_that_takes_longer_than_a_frame_is_warned_of() {
	log::set_logger(&WARNINGS).expect("this is the only test of its binary");
	log::set_max_level(LevelFilter::Warn);
	let mut app = TestApp::new();

	app.update(|_| thread::sleep(Duration::from_millis(20)));

	let warnings = WARNINGS.0.lock().expect("no test panics while it logs");
	let warning = warnings.last().expect("the turn is warned of");
	assert!(
		warning.starts_with("a turn took ") && warning.ends_with(", which is longer than a frame"),
		"the warning says how long the turn took: {warning}"
	);
}
