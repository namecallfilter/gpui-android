//! `gpui-android dev` builds an app in WASM mode for `wasm32-unknown-unknown` each time a file of
//! its Cargo workspace changes, and writes each build to the device, where the debuggable app loads
//! it in place of the one that runs.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{self, Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime};
use std::{env, fs, io};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Deserializer;

use crate::adb::{Adb, AppId};
use crate::watch::Watch;

const TARGET: &str = "wasm32-unknown-unknown";

/// The options of `gpui-android dev`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
	app_id: Option<AppId>,
	serial: Option<OsString>,
	package: Option<OsString>,
	features: Option<OsString>,
	profile: Option<OsString>,
	manifest_path: Option<OsString>,
	watch: Vec<PathBuf>,
	ignore: Vec<PathBuf>,
	once: bool,
	/// The arguments after `--`, which `cargo build` takes.
	cargo_args: Vec<OsString>,
}

impl Options {
	/// Parses the arguments that follow `dev`.
	pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self> {
		let mut options = Self::default();
		let mut args = args.into_iter();
		while let Some(arg) = args.next() {
			let mut value = || {
				args.next()
					.with_context(|| format!("{} takes a value", arg.display()))
			};
			match arg.to_str() {
				Some("--app-id") => options.app_id = Some(value()?.to_string_lossy().parse()?),
				Some("-s") => options.serial = Some(value()?),
				Some("-p" | "--package") => options.package = Some(value()?),
				Some("--features") => options.features = Some(value()?),
				Some("--profile") => options.profile = Some(value()?),
				Some("--manifest-path") => options.manifest_path = Some(value()?),
				Some("--watch") => options.watch.push(value()?.into()),
				Some("--ignore") => options.ignore.push(value()?.into()),
				Some("--once") => options.once = true,
				Some("--") => {
					options.cargo_args = args.collect();
					break;
				}
				_ => bail!("{} is not an option of `gpui-android dev`", arg.display()),
			}
		}
		Ok(options)
	}
}

/// Builds the app and writes the build to the device, and then, unless `options.once`, does so again
/// each time the files of the app's Cargo workspace, and those that `options.watch` names, change
/// and settle, until the process is ended.
///
/// A build that fails, or that cannot be written to the device, is reported, and the next change is
/// waited for, unless `options.once`, when it is returned.
pub fn run(options: Options) -> Result<()> {
	let Options {
		app_id,
		serial,
		package,
		features,
		profile,
		manifest_path,
		watch,
		ignore,
		once,
		cargo_args,
	} = options;
	check_target()?;
	let mut build_args = vec![
		OsString::from("--profile"),
		profile.unwrap_or_else(|| "release".into()),
	];
	if let Some(features) = features {
		build_args.extend(["--features".into(), features]);
	}
	build_args.extend(cargo_args);
	let cargo = Cargo::new(manifest_path, package.as_deref(), build_args)?;
	let root = cargo.workspace_root()?;
	let absolute = |paths: &[PathBuf]| -> Result<Vec<PathBuf>> {
		paths
			.iter()
			.map(|path| {
				absolute(path).with_context(|| format!("{} cannot be found", path.display()))
			})
			.collect()
	};
	let mut roots = vec![root.clone()];
	roots.extend(absolute(&watch)?);
	let mut watch = Watch::new(roots, absolute(&ignore)?)
		.context("the files of the app's Cargo workspace cannot be read")?;
	let app_ids = match app_id {
		Some(app_id) => vec![app_id],
		None => find_app_ids(watch.files().filter(|file| file.starts_with(&root)))?,
	};
	let adb = Adb::new(serial);
	let app_id = adb.first_debuggable(app_ids)?;

	let mut session = Session {
		cargo,
		adb,
		app_id,
		pushed: None,
	};
	if !once {
		let roots: Vec<String> = watch
			.roots()
			.iter()
			.map(|root| root.display().to_string())
			.collect();
		println!("Watching {} for changes.", roots.join(", "));
	}
	loop {
		let reloaded = session.reload();
		if once {
			return reloaded;
		}
		if let Err(error) = reloaded {
			eprintln!("Error: {error:#}");
		}
		watch
			.wait()
			.context("the files of the app's Cargo workspace cannot be read")?;
	}
}

/// Checks that the Rust toolchain has the standard library for `wasm32-unknown-unknown`.
fn check_target() -> Result<()> {
	let output = tool("RUSTC", "rustc")
		.args(["--print", "target-libdir", "--target", TARGET])
		.output()
		.context("rustc cannot be run")?;
	ensure!(
		output.status.success(),
		"rustc cannot build for {TARGET}: {}",
		String::from_utf8_lossy(&output.stderr).trim()
	);
	let libdir = String::from_utf8_lossy(&output.stdout);
	ensure!(
		Path::new(libdir.trim_end()).is_dir(),
		"the Rust target {TARGET} is not installed: install it with `rustup target add {TARGET}`"
	);
	Ok(())
}

/// The application IDs that the app can have on the device, if the Gradle build files among `files`
/// give it one alone: that one with each `applicationIdSuffix` that they give, and then without.
fn find_app_ids<'a>(files: impl Iterator<Item = &'a Path>) -> Result<Vec<AppId>> {
	let mut ids = BTreeSet::new();
	let mut suffixes = BTreeSet::new();
	for file in files.filter(|file| {
		file.file_name()
			.is_some_and(|name| name == "build.gradle.kts" || name == "build.gradle")
	}) {
		let gradle = fs::read_to_string(file)
			.with_context(|| format!("{} cannot be read", file.display()))?;
		for line in gradle.lines() {
			ids.extend(setting(line, "applicationId").and_then(|id| id.parse::<AppId>().ok()));
			suffixes.extend(setting(line, "applicationIdSuffix").map(str::to_owned));
		}
	}
	if ids.len() > 1 {
		let ids: Vec<String> = ids.iter().map(AppId::to_string).collect();
		bail!(
			"the Gradle build files of the app's Cargo workspace give several application IDs, {}: pass the app's with --app-id",
			ids.join(", ")
		);
	}
	let id = ids.pop_first().context(
		"no Gradle build file of the app's Cargo workspace gives an application ID: pass the app's with --app-id",
	)?;
	let mut app_ids: Vec<AppId> = suffixes
		.iter()
		.filter_map(|suffix| format!("{id}{suffix}").parse().ok())
		.collect();
	app_ids.push(id);
	Ok(app_ids)
}

/// The string that a line of a Gradle build file sets `name` to, if it sets it to one, as
/// `applicationId = "com.example.app"` and `applicationId 'com.example.app'` do.
fn setting<'a>(line: &'a str, name: &str) -> Option<&'a str> {
	let value = line.trim_start().strip_prefix(name)?.trim_start();
	let value = value.strip_prefix('=').unwrap_or(value).trim_start();
	let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
	let (setting, _) = value.strip_prefix(quote)?.split_once(quote)?;
	Some(setting)
}

/// `path` made absolute with each `..` taken off lexically, as [`path::absolute`] does on Windows
/// alone, so that it is the path of the files that the watch walks to from the workspace's root.
fn absolute(path: &Path) -> io::Result<PathBuf> {
	let mut absolute = PathBuf::new();
	for component in path::absolute(path)?.components() {
		if component == Component::ParentDir {
			absolute.pop();
		} else {
			absolute.push(component);
		}
	}
	Ok(absolute)
}

/// The Cargo and rustc that `CARGO` and `RUSTC` name, as Cargo's own subcommands and Cargo run
/// them, or else those on `PATH`.
fn tool(variable: &str, default: &str) -> Command {
	Command::new(env::var_os(variable).unwrap_or_else(|| default.into()))
}

/// Cargo, for the app's package.
#[derive(Debug)]
struct Cargo {
	/// The package's manifest, as Cargo names it in its messages.
	manifest: PathBuf,
	/// The arguments that `cargo build` takes besides those that build the module.
	build_args: Vec<OsString>,
}

impl Cargo {
	/// Finds the package that `package` names in the Cargo workspace, or else the package, of the
	/// manifest that `manifest_path` names, or else of the one in the current directory.
	fn new(
		manifest_path: Option<OsString>, package: Option<&OsStr>, build_args: Vec<OsString>,
	) -> Result<Self> {
		let manifest = if let Some(package) = package {
			package_manifest(manifest_path, package)?
		} else {
			let mut locate = tool("CARGO", "cargo");
			locate.arg("locate-project");
			if let Some(manifest_path) = manifest_path {
				locate.arg("--manifest-path").arg(manifest_path);
			}
			locate_project(&mut locate).context("the app's package cannot be found")?
		};
		Ok(Self {
			manifest,
			build_args,
		})
	}

	fn workspace_root(&self) -> Result<PathBuf> {
		let manifest = locate_project(self.command("locate-project").arg("--workspace"))
			.context("the app's Cargo workspace cannot be found")?;
		Ok(manifest
			.parent()
			.expect("a manifest is a file in a directory")
			.to_owned())
	}

	/// Builds the package's library, whose diagnostics Cargo writes to the terminal, and returns its
	/// module.
	fn build(&self) -> Result<PathBuf> {
		let output = self
			.command("build")
			.args(["--lib", "--target", TARGET])
			.args(["--message-format", "json-render-diagnostics"])
			.args(&self.build_args)
			.stderr(Stdio::inherit())
			.output()
			.context("cargo cannot be run")?;
		ensure!(output.status.success(), "the build failed");
		module(&output.stdout, &self.manifest)
	}

	fn command(&self, subcommand: &str) -> Command {
		let mut cargo = tool("CARGO", "cargo");
		cargo
			.arg(subcommand)
			.arg("--manifest-path")
			.arg(&self.manifest);
		cargo
	}
}

/// The manifest of the package named `package` in the Cargo workspace of the manifest that
/// `manifest_path` names, or else of the one in the current directory.
fn package_manifest(manifest_path: Option<OsString>, package: &OsStr) -> Result<PathBuf> {
	#[derive(Deserialize)]
	struct Metadata {
		packages: Vec<Package>,
	}
	#[derive(Deserialize)]
	struct Package {
		name: String,
		manifest_path: PathBuf,
	}

	let mut metadata = tool("CARGO", "cargo");
	metadata.args(["metadata", "--no-deps", "--format-version", "1"]);
	if let Some(manifest_path) = manifest_path {
		metadata.arg("--manifest-path").arg(manifest_path);
	}
	let output = metadata
		.stderr(Stdio::inherit())
		.output()
		.context("cargo cannot be run")?;
	ensure!(output.status.success(), "`cargo metadata` failed");
	let Metadata { packages } =
		serde_json::from_slice(&output.stdout).context("Cargo wrote metadata that is not JSON")?;
	packages
		.into_iter()
		.find(|found| found.name.as_str() == package)
		.map(|found| found.manifest_path)
		.with_context(|| format!("the Cargo workspace has no package {}", package.display()))
}

fn locate_project(command: &mut Command) -> Result<PathBuf> {
	let output = command
		.args(["--message-format", "plain"])
		.stderr(Stdio::inherit())
		.output()
		.context("cargo cannot be run")?;
	ensure!(output.status.success(), "`cargo locate-project` failed");
	let manifest = String::from_utf8(output.stdout).context("the manifest's path is not UTF-8")?;
	Ok(PathBuf::from(manifest.trim_end()))
}

/// One of the messages that `cargo build --message-format json` writes, one a line.
#[derive(Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
enum Message {
	CompilerArtifact {
		manifest_path: PathBuf,
		filenames: Vec<PathBuf>,
	},
	#[serde(other)]
	Other,
}

/// The module that Cargo built of the package whose manifest is `manifest`, as its messages name
/// it. A dependency whose library is a `cdylib` too has a module of its own.
fn module(messages: &[u8], manifest: &Path) -> Result<PathBuf> {
	for message in Deserializer::from_slice(messages).into_iter() {
		if let Message::CompilerArtifact {
			manifest_path,
			filenames,
		} = message.context("Cargo wrote a message that is not JSON")?
			&& manifest_path == manifest
			&& let Some(module) = filenames
				.into_iter()
				.find(|file| file.extension() == Some(OsStr::new("wasm")))
		{
			return Ok(module);
		}
	}
	bail!(
		"Cargo built no module of {}: --manifest-path names the app's package, whose library has the crate type `cdylib`",
		manifest.display()
	)
}

/// The app that each build is written to.
#[derive(Debug)]
struct Session {
	cargo: Cargo,
	adb: Adb,
	app_id: AppId,
	/// When the module that was last written to the device was built.
	pushed: Option<SystemTime>,
}

impl Session {
	/// Builds the module, and writes it to the device unless it is the one that was written last.
	fn reload(&mut self) -> Result<()> {
		let building = Instant::now();
		let module = self.cargo.build()?;
		let built = building.elapsed();
		let modified = fs::metadata(&module)
			.and_then(|metadata| metadata.modified())
			.with_context(|| format!("{} cannot be read", module.display()))?;
		if self.pushed == Some(modified) {
			println!("Built in {built:.1?}, the same module as before.");
			return Ok(());
		}
		let pushing = Instant::now();
		self.adb.push(&self.app_id, &module)?;
		self.pushed = Some(modified);
		println!(
			"Built in {built:.1?}, and pushed to {} in {:.1?}.",
			self.app_id,
			pushing.elapsed()
		);
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use std::process;

	use super::*;

	fn parse(args: &[&str]) -> Result<Options> {
		Options::parse(args.iter().map(OsString::from))
	}

	#[test]
	fn parses_each_option() {
		let options = parse(&[
			"--app-id",
			"com.example.my_app",
			"-s",
			"emulator-5554",
			"-p",
			"my-app",
			"--features",
			"logging",
			"--profile",
			"dev",
			"--manifest-path",
			"../my-app/Cargo.toml",
			"--watch",
			"../widgets",
			"--ignore",
			"assets",
			"--once",
			"--",
			"--locked",
			"--once",
		])
		.unwrap();

		assert_eq!(options, Options {
			app_id: Some("com.example.my_app".parse().unwrap()),
			serial: Some("emulator-5554".into()),
			package: Some("my-app".into()),
			features: Some("logging".into()),
			profile: Some("dev".into()),
			manifest_path: Some("../my-app/Cargo.toml".into()),
			watch: vec!["../widgets".into()],
			ignore: vec!["assets".into()],
			once: true,
			cargo_args: vec!["--locked".into(), "--once".into()],
		});
		assert_eq!(
			parse(&["--package", "my-app"]).unwrap().package,
			Some("my-app".into())
		);
		assert_eq!(parse(&[]).unwrap(), Options::default());
	}

	#[test]
	fn takes_no_unknown_option_option_without_its_value_or_unsafe_app_id() {
		for args in [&["--verbose"][..], &["--watch"], &["--profile"], &[
			"--app-id",
			"com.example.app; reboot",
		]] {
			assert!(parse(args).is_err(), "{args:?}");
		}
	}

	#[test]
	fn makes_a_path_that_climbs_out_of_the_current_directory_the_one_it_names() {
		let current = env::current_dir().unwrap();
		let parent = current.parent().unwrap();
		assert_eq!(
			absolute(Path::new("../app/./assets/../assets")).unwrap(),
			parent.join("app").join("assets")
		);
	}

	#[test]
	fn reads_the_string_that_a_gradle_line_sets() {
		for (line, name, value) in [
			(
				"\t\tapplicationId = \"com.example.my_app\"",
				"applicationId",
				Some("com.example.my_app"),
			),
			(
				"applicationId \"com.example.groovy\"",
				"applicationId",
				Some("com.example.groovy"),
			),
			(
				"applicationId 'com.example.quoted'",
				"applicationId",
				Some("com.example.quoted"),
			),
			("applicationIdSuffix = \".debug\"", "applicationId", None),
			(
				"applicationIdSuffix = \".debug\"",
				"applicationIdSuffix",
				Some(".debug"),
			),
			("namespace = \"com.example.my_app\"", "applicationId", None),
		] {
			assert_eq!(setting(line, name), value, "{line}");
		}
	}

	#[test]
	fn finds_the_application_id_in_the_workspace_if_one_alone_is_given_with_its_suffixes() {
		let root = env::temp_dir().join(format!("gpui-android-cli-app-id-{}", process::id()));
		let write = |file: &str, gradle: &str| {
			let file = root.join(file);
			fs::create_dir_all(file.parent().unwrap()).unwrap();
			fs::write(file, gradle).unwrap();
		};
		let app_ids = || {
			let watch = Watch::new(vec![root.clone()], Vec::new()).unwrap();
			find_app_ids(watch.files())
				.map(|ids| ids.iter().map(AppId::to_string).collect::<Vec<_>>())
		};
		write(
			"app/build.gradle.kts",
			"android {\n\tdefaultConfig {\n\t\tapplicationId = \"com.example.my_app\"\n\t}\n\tbuildTypes {\n\t\tdebug {\n\t\t\tapplicationIdSuffix = \".debug\"\n\t\t}\n\t}\n}\n",
		);
		write("build.gradle.kts", "plugins {}\n");
		write(
			"app/build/tmp/build.gradle.kts",
			"applicationId = \"com.example.built\"\n",
		);

		assert_eq!(app_ids().unwrap(), [
			"com.example.my_app.debug",
			"com.example.my_app"
		]);

		write(
			"other/build.gradle",
			"applicationId \"com.example.other\"\n",
		);
		let error = app_ids().unwrap_err().to_string();
		assert!(
			error.contains("com.example.my_app, com.example.other"),
			"{error}"
		);

		fs::remove_dir_all(root).unwrap();
	}

	#[test]
	fn finds_the_module_of_the_app_among_the_files_that_cargo_built() {
		let messages = br#"{"reason":"compiler-artifact","manifest_path":"/gpui/crates/gpui-android-core/Cargo.toml","filenames":["/t/release/deps/libgpui_android_core.rlib"],"fresh":true}
{"reason":"compiler-artifact","manifest_path":"/my-widgets/Cargo.toml","filenames":["/t/release/deps/libmy_widgets.rlib","/t/release/deps/my_widgets.wasm"],"fresh":true}
{"reason":"build-script-executed","package_id":"x"}
{"reason":"compiler-artifact","manifest_path":"/my-app/Cargo.toml","filenames":["/t/release/libmy_app.rlib","/t/release/my_app.wasm"],"fresh":false}
{"reason":"build-finished","success":true}
"#;
		let manifest = Path::new("/my-app/Cargo.toml");

		assert_eq!(
			module(messages, manifest).unwrap(),
			Path::new("/t/release/my_app.wasm")
		);
		assert!(module(br#"{"reason":"build-finished","success":true}"#, manifest).is_err());
	}
}
