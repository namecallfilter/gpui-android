//! Writes the counter example's screen after a tap on "Add one" to standard output, as an SVG:
//! `cargo run -p gpui-android-preview --example counter > counter.svg`.

use std::io::{self, Write};

use gpui_android_preview::Preview;

fn main() -> io::Result<()> {
	let mut preview = Preview::new(412., 915.);
	preview
		.app()
		.update(counter::open)
		.expect("the app has no window yet");
	preview
		.tap_tag("add-one")
		.expect("the counter shows its add-one button");
	io::stdout().write_all(preview.svg().as_bytes())
}
