//! `gpui-android new <path>` makes a new gpui-android app in `path`: a Rust library and an Android
//! app that the Gradle plugin builds it for, which use the published engine, host and Gradle plugin
//! of this program's version, or those of a checkout of gpui-android that `--gpui-path` names.
//!
//! `gpui-android dev` builds an app in WASM mode for `wasm32-unknown-unknown` each time a file of
//! its Cargo workspace changes, and writes each build to the connected device, where the debuggable
//! app loads it in place of the one that runs, as `gpui-android-wasm` describes.

mod adb;
mod dev;
mod watch;

use std::ffi::OsString;
use std::path::{self, Path, PathBuf};
use std::{env, fs};

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::adb::AppId;

const USAGE: &str = "\
usage: gpui-android new [<options>] <path>
       gpui-android dev [<options>] [-- <arguments of cargo build>]

Options of `new`:
    --name <name>           the app's Cargo package, the directory's name if not given
    --app-id <id>           the app's application ID, com.example.<library> if not given
    --gpui-path <path>      a checkout of gpui-android, whose engine, host and Gradle plugin the app
                            builds from in place of the published ones of this version

Options of `dev`:
    -p, --package <name>    the app's package, if not that of the manifest
    --features <features>   the package's features to build with
    --app-id <id>           the app's application ID, if its Gradle build files give none or several
    -s <serial>             the device, if several are connected
    --profile <name>        the Cargo profile to build with, release if not given
    --manifest-path <path>  the app's Cargo.toml, if not that of the current directory
    --watch <path>          also watches the files in path, such as those of a path dependency
    --ignore <path>         leaves the files in path out of those watched
    --once                  builds and pushes the app once, without watching its files

`dev` builds on no change to a Kotlin, XML or Markdown file, which Gradle reads, not Cargo. It runs
the cargo that CARGO names, the rustc that RUSTC names and the adb that ADB names, or else the one
in ANDROID_HOME, and else those on PATH.";

/// The text files of a new app, each at its path in the app, with `{{name}}`, `{{library}}`,
/// `{{app-id}}`, `{{version}}` and `{{gpui}}` for the app's name, its library's, its application
/// ID, this program's version and the path of the checkout, and lines of one [`Source`] alone, as
/// [`Source::fill`] says.
const TEMPLATE: [(&str, &str); 10] = [
	(".gitignore", include_str!("../template/gitignore")),
	("README.md", include_str!("../template/README.md")),
	("Cargo.toml", include_str!("../template/Cargo.toml.in")),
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

/// The Gradle wrapper of `android/` in the checkout, which the published crate has a copy of.
const WRAPPER: [(&str, &[u8]); 4] = [
	("gradlew", include_bytes!("../template/gradlew")),
	("gradlew.bat", include_bytes!("../template/gradlew.bat")),
	(
		"gradle/wrapper/gradle-wrapper.jar",
		include_bytes!("../template/gradle/wrapper/gradle-wrapper.jar"),
	),
	(
		"gradle/wrapper/gradle-wrapper.properties",
		include_bytes!("../template/gradle/wrapper/gradle-wrapper.properties"),
	),
];

fn main() -> Result<()> {
	let mut args = env::args_os().skip(1);
	match args.next() {
		Some(command) if command == "new" => {
			let options = NewOptions::parse(args).map_err(|error| anyhow!("{error}\n\n{USAGE}"))?;
			new(&options)?;
			println!(
				"Made {}. Build it and install it on the connected device with:\n\n\tcd {}\n\t./gradlew installDebug",
				options.dir.display(),
				options.dir.display()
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

/// The options of `gpui-android new`.
struct NewOptions {
	dir: PathBuf,
	name: Option<String>,
	app_id: Option<AppId>,
	gpui_path: Option<PathBuf>,
}

impl NewOptions {
	/// Parses the arguments that follow `new`.
	fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self> {
		let mut dir = None;
		let mut name = None;
		let mut app_id = None;
		let mut gpui_path = None;
		let mut args = args.into_iter();
		while let Some(arg) = args.next() {
			let mut value = || {
				args.next()
					.with_context(|| format!("{} takes a value", arg.display()))
			};
			match arg.to_str() {
				Some("--name") => {
					name = Some(
						value()?
							.into_string()
							.map_err(|name| anyhow!("{} is not a name", name.display()))?,
					);
				}
				Some("--app-id") => app_id = Some(value()?.to_string_lossy().parse()?),
				Some("--gpui-path") => gpui_path = Some(value()?.into()),
				Some(option) if option.starts_with('-') => {
					bail!("{option} is not an option of `gpui-android new`")
				}
				_ if dir.is_none() => dir = Some(arg.into()),
				_ => bail!("`gpui-android new` takes one path"),
			}
		}
		Ok(Self {
			dir: dir.context("`gpui-android new` takes the app's path")?,
			name,
			app_id,
			gpui_path,
		})
	}
}

/// Where an app's engine, host and Gradle plugin come from.
enum Source {
	/// crates.io and Maven Central, at this program's version.
	Published,
	/// A checkout of gpui-android, by its path with `/` between its components, as Gradle and Cargo
	/// take it on every platform.
	Checkout(String),
}

impl Source {
	fn checkout(path: &Path) -> Result<Self> {
		let path =
			path::absolute(path).with_context(|| format!("{} cannot be found", path.display()))?;
		ensure!(
			path.join("crates/gpui-android/Cargo.toml").is_file(),
			"{} is not a checkout of gpui-android",
			path.display()
		);
		Ok(Self::Checkout(
			path.display().to_string().replace('\\', "/"),
		))
	}

	/// A template file's text for an app of this source: the lines that start with `{{published}}`
	/// or `{{checkout}}` are kept, without that marker, in an app of that source alone, and
	/// `{{version}}` and `{{gpui}}` are replaced.
	fn fill(&self, template: &str) -> String {
		let (kept, left_out) = match self {
			Self::Published => ("{{published}}", "{{checkout}}"),
			Self::Checkout(_) => ("{{checkout}}", "{{published}}"),
		};
		let text: String = template
			.split_inclusive('\n')
			.filter(|line| !line.starts_with(left_out))
			.map(|line| line.strip_prefix(kept).unwrap_or(line))
			.collect();
		let text = text.replace("{{version}}", env!("CARGO_PKG_VERSION"));
		match self {
			Self::Published => text,
			Self::Checkout(path) => text.replace("{{gpui}}", path),
		}
	}
}

fn new(options: &NewOptions) -> Result<()> {
	let NewOptions {
		dir,
		name,
		app_id,
		gpui_path,
	} = options;
	let name = match name {
		Some(name) => name,
		None => dir
			.file_name()
			.and_then(|name| name.to_str())
			.with_context(|| format!("{} names no directory", dir.display()))?,
	};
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
	let app_id = match app_id {
		Some(app_id) => app_id.to_string(),
		None => format!("com.example.{library}"),
	};
	let source = match gpui_path {
		Some(path) => Source::checkout(path)?,
		None => Source::Published,
	};
	for (path, template) in TEMPLATE {
		let text = source
			.fill(template)
			.replace("{{name}}", name)
			.replace("{{library}}", &library)
			.replace("{{app-id}}", &app_id);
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
