//! What the compiler says of an app's library that uses the attribute, rightly and wrongly.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Checks a library of `source`, and returns its warnings and errors as `line:column: level:
/// message`.
fn diagnostics(name: &str, source: &str) -> Vec<String> {
	let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
	fs::create_dir_all(&dir).expect("the library's directory is made");
	let manifest = format!(
		"[package]\nname = {name:?}\nedition = \"2024\"\n\n\
		[lib]\npath = \"lib.rs\"\ncrate-type = [\"cdylib\", \"rlib\"]\n\n\
		[dependencies]\ngpui-android-macros = {{ path = {:?} }}\n\n\
		[workspace]\n",
		env!("CARGO_MANIFEST_DIR"),
	);
	fs::write(dir.join("Cargo.toml"), manifest).expect("the manifest is written");
	fs::write(dir.join("lib.rs"), source).expect("the source is written");

	let output = Command::new(env!("CARGO"))
		.args([
			"check",
			"--offline",
			"--color=never",
			"--message-format=short",
			"--target-dir",
		])
		.arg(dir.join("target"))
		.current_dir(&dir)
		.output()
		.expect("cargo runs");

	let stderr = String::from_utf8(output.stderr).expect("cargo writes UTF-8");
	let diagnostics: Vec<String> = stderr
		.lines()
		.filter_map(|line| line.strip_prefix("lib.rs:"))
		.map(str::to_owned)
		.collect();
	assert_eq!(
		output.status.success(),
		!diagnostics.iter().any(|line| line.contains(" error")),
		"{stderr}"
	);
	diagnostics
}

// Checking a library generates no code, so the functions of one can all be entry points.
#[test]
fn accepts_a_function_of_any_name_visibility_and_attributes() {
	let source = r#"
#[cfg_attr(any(), gpui_android_macros::main)]
pub fn main() {}

mod private {
	#[gpui_android_macros::main]
	fn main() {}
}

mod public {
	#[gpui_android_macros::main]
	pub fn app() {}
}

mod restricted {
	#[gpui_android_macros::main]
	pub(in crate::restricted) fn app() {}
}

mod conditional {
	#[cfg_attr(all(), gpui_android_macros::main)]
	fn main() {}
}

mod attributes {
	/// Runs the app.
	#[inline(never)]
	#[gpui_android_macros::main]
	/// Once.
	#[cold]
	fn main() {}
}

mod qualified {
	#[gpui_android_macros::main]
	const extern "C" fn r#loop() {}
}

mod named_as_the_symbol {
	#[gpui_android_macros::main]
	fn gpui_android_main() {}
}

mod diverging {
	#[gpui_android_macros::main]
	fn main() -> ! {
		loop {}
	}
}
"#;

	assert_eq!(diagnostics("accepted", source), [""; 0]);
}

#[test]
fn rejects_what_the_host_cannot_run() {
	let source = r#"
#[gpui_android_macros::main(app)]
fn with_arguments() {}

#[gpui_android_macros::main]
/// An app.
pub(crate) struct App;

#[gpui_android_macros::main]
impl App {
	fn run() {}
}

#[gpui_android_macros::main]
const RUN: fn() = || {};

#[gpui_android_macros::main]
unsafe extern "C" {
	fn run();
}

#[gpui_android_macros::main]
pub async fn asynchronous() {}

#[gpui_android_macros::main]
fn generic<T>() {}

#[gpui_android_macros::main]
fn with_parameters(_count: u32) {}

#[gpui_android_macros::main]
pub unsafe fn with_requirements() {}

#[gpui_android_macros::main]
fn returning() -> u32 {
	0
}
"#;

	assert_eq!(diagnostics("rejected", source), [
		"2:29: error: `#[gpui::android::main]` takes no arguments",
		"7:12: error: only a function can be the app's entry point",
		"10:1: error: only a function can be the app's entry point",
		"15:7: error: only a function can be the app's entry point",
		"17:1: error: only a function can be the app's entry point",
		"23:5: error: the app's entry point cannot be `async`",
		"26:4: error: the app's entry point cannot be generic",
		"29:19: error: the app's entry point cannot have parameters",
		"32:5: error: the app's entry point cannot be `unsafe`",
		"34:1: error[E0308]: mismatched types: expected `()`, found `u32`",
	]);
}
