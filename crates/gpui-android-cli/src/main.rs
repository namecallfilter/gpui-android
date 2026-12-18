//! `gpui-android new <path>` makes a new gpui-android app in `path`, named after its last
//! component: a Rust library and an Android app that the Gradle plugin builds it for, which use
//! the engine and host of the checkout of gpui-android that this program is built from.
//!
//! `gpui-android dev` builds an app in WASM mode for `wasm32-unknown-unknown` each time a file of
//! its Cargo workspace changes, and writes each build to the connected device, where the debuggable
//! app loads it in place of the one that runs, as `gpui-android-wasm` describes.

mod adb;
mod dev;
mod watch;

use std::path::Path;
use std::{env, fs};

use anyhow::{Context, Result, anyhow, bail, ensure};

const USAGE: &str = "\
usage: gpui-android new <path>
       gpui-android dev [<options>]

Options of `dev`:
    --app-id <id>           the app's application ID, if its Gradle build files give none or several
    -s <serial>             the device, if several are connected
    --profile <name>        the Cargo profile to build with, release if not given
    --manifest-path <path>  the app's Cargo.toml, if not that of the current directory
    --once                  builds and pushes the app once, without watching its files";

/// The text files of a new app, each at its path in the app, with `{{name}}`, `{{library}}` and
/// `{{gpui}}` for the app's name, its library's and the path of the checkout.
const TEMPLATE: [(&str, &str); 10] = [
	(".gitignore", include_str!("../template/gitignore")),
	("README.md", include_str!("../template/README.md")),
	("Cargo.toml", include_str!("../template/Cargo.toml")),
	("src/lib.rs", include_str!("../template/src/lib.rs")),
	(
		"settings.gradle.kts",
		include_str!("../template/settings.gradle.kts"),
	),
	(
		"build.gradle.kts",
		include_str!("../template/build.gradle.kts"),
	),
	(
		"gradle.properties",
		include_str!("../template/gradle.properties"),
	),
	(
		"app/build.gradle.kts",
		include_str!("../template/app/build.gradle.kts"),
	),
	(
		"app/src/main/AndroidManifest.xml",
		include_str!("../template/app/src/main/AndroidManifest.xml"),
	),
	(
		"app/src/androidTest/kotlin/AppTest.kt",
		include_str!("../template/app/src/androidTest/kotlin/AppTest.kt"),
	),
];

const WRAPPER: [(&str, &[u8]); 4] = [
	("gradlew", include_bytes!("../../../android/gradlew")),
	(
		"gradlew.bat",
		include_bytes!("../../../android/gradlew.bat"),
	),
	(
		"gradle/wrapper/gradle-wrapper.jar",
		include_bytes!("../../../android/gradle/wrapper/gradle-wrapper.jar"),
	),
	(
		"gradle/wrapper/gradle-wrapper.properties",
		include_bytes!("../../../android/gradle/wrapper/gradle-wrapper.properties"),
	),
];

fn main() -> Result<()> {
	let mut args = env::args_os().skip(1);
	match args.next() {
		Some(command) if command == "new" => {
			let (Some(path), None) = (args.next(), args.next()) else {
				bail!(USAGE);
			};
			let dir = Path::new(&path);
			new(dir)?;
			println!(
				"Made {}. Build it and install it on the connected device with:\n\n\tcd {}\n\t./gradlew installDebug",
				dir.display(),
				dir.display()
			);
			Ok(())
		}
		Some(command) if command == "dev" => {
			let options =
				dev::Options::parse(args).map_err(|error| anyhow!("{error}\n\n{USAGE}"))?;
			dev::run(options)
		}
		_ => bail!(USAGE),
	}
}

fn new(dir: &Path) -> Result<()> {
	let name = dir
		.file_name()
		.and_then(|name| name.to_str())
		.with_context(|| format!("{} names no directory", dir.display()))?;
	ensure!(
		name.starts_with(|c: char| c.is_ascii_alphabetic())
			&& name
				.chars()
				.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
		"an app's name starts with a letter and has only letters, digits, `-` and `_`, which `{name}` does not"
	);
	if dir.exists() {
		let mut entries =
			fs::read_dir(dir).with_context(|| format!("{} cannot be read", dir.display()))?;
		ensure!(entries.next().is_none(), "{} is not empty", dir.display());
	}

	let library = name.replace('-', "_");
	// Gradle and Cargo take a path with `/` between its components on every platform.
	let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
		.ancestors()
		.nth(2)
		.expect("this crate is in `crates/` of the checkout")
		.display()
		.to_string()
		.replace('\\', "/");
	for (path, text) in TEMPLATE {
		let text = text
			.replace("{{name}}", name)
			.replace("{{library}}", &library)
			.replace("{{gpui}}", &checkout);
		write(&dir.join(path), text.as_bytes())?;
	}
	for (path, bytes) in WRAPPER {
		write(&dir.join(path), bytes)?;
	}
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		fs::set_permissions(dir.join("gradlew"), fs::Permissions::from_mode(0o755))
			.context("gradlew cannot be made executable")?;
	}
	Ok(())
}

fn write(path: &Path, contents: &[u8]) -> Result<()> {
	let parent = path.parent().expect("a file of the app is in a directory");
	fs::create_dir_all(parent).with_context(|| format!("{} cannot be made", parent.display()))?;
	fs::write(path, contents).with_context(|| format!("{} cannot be written", path.display()))
}
