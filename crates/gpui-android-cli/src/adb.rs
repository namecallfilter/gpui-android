//! Writes a module where a debuggable app in WASM mode loads its next one from, with `adb`.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;
use std::{env, fmt};

use anyhow::{Context, Result, ensure};

/// Where a debuggable app in WASM mode loads a new module from, in its data directory.
const DEV_MODULE: &str = "files/gpui/dev.wasm";

/// An Android app's application ID, such as `com.example.app`: names of letters, digits and `_`
/// that start with a letter, joined by `.`, which a shell takes as they are.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppId(String);

impl FromStr for AppId {
	type Err = anyhow::Error;

	fn from_str(id: &str) -> Result<Self> {
		let name = |name: &str| {
			name.starts_with(|c: char| c.is_ascii_alphabetic())
				&& name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
		};
		ensure!(
			id.contains('.') && id.split('.').all(name),
			"`{id}` is not an application ID, such as com.example.app"
		);
		Ok(Self(id.to_owned()))
	}
}

impl fmt::Display for AppId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

/// `adb`, for the device that `serial` names, or else the one that `ANDROID_SERIAL` names or that is
/// connected alone.
#[derive(Debug)]
pub struct Adb {
	program: PathBuf,
	serial: Option<OsString>,
}

impl Adb {
	pub fn new(serial: Option<OsString>) -> Self {
		Self {
			program: program(env::var_os("ADB"), env::var_os("ANDROID_HOME")),
			serial,
		}
	}

	/// The first of `app_ids` that is a debuggable app on the device, or else the last one's error.
	pub fn first_debuggable(&self, app_ids: Vec<AppId>) -> Result<AppId> {
		let mut app_ids = app_ids.into_iter();
		let mut app_id = app_ids.next().expect("the app has an application ID");
		loop {
			match (self.check(&app_id), app_ids.next()) {
				(Ok(()), _) => return Ok(app_id),
				(Err(error), None) => return Err(error),
				(Err(_), Some(next)) => app_id = next,
			}
		}
	}

	/// Checks that the app is installed on the device and debuggable, so that `run-as` can write its
	/// files.
	fn check(&self, app_id: &AppId) -> Result<()> {
		run(self.shell(&format!("run-as {app_id} true"))).with_context(|| {
			format!("{app_id} is not a debuggable app on the device: install a debug build of it")
		})
	}

	/// Writes the module to the app's `files/gpui/dev.wasm` whole, by moving a copy there, which the
	/// app then loads.
	pub fn push(&self, app_id: &AppId, module: &Path) -> Result<()> {
		let [push, install, remove] = self.push_commands(app_id, module);
		run(push)?;
		let installed = run(install);
		let removed = run(remove);
		installed.and(removed)
	}

	// `adb push` cannot write to the app's files, and the app can read what it writes but not remove it.
	fn push_commands(&self, app_id: &AppId, module: &Path) -> [Command; 3] {
		let staged = format!("/data/local/tmp/gpui-{app_id}.wasm");
		let mut push = self.adb();
		push.arg("push").arg(module).arg(&staged);
		let install = format!(
			"run-as {app_id} sh -c 'mkdir -p files/gpui && cp {staged} {DEV_MODULE}.part && mv {DEV_MODULE}.part {DEV_MODULE}'"
		);
		[
			push,
			self.shell(&install),
			self.shell(&format!("rm -f {staged}")),
		]
	}

	// `adb shell` joins its arguments with spaces, so the device's shell takes the command as it is.
	fn shell(&self, command: &str) -> Command {
		let mut adb = self.adb();
		adb.args(["shell", command]);
		adb
	}

	fn adb(&self) -> Command {
		let mut adb = Command::new(&self.program);
		if let Some(serial) = &self.serial {
			adb.arg("-s").arg(serial);
		}
		adb
	}
}

/// The `adb` that `ADB` names, or else the one of the SDK that `ANDROID_HOME` names, or else the one
/// on `PATH`.
fn program(adb: Option<OsString>, android_home: Option<OsString>) -> PathBuf {
	match (adb, android_home) {
		(Some(adb), _) => adb.into(),
		(None, Some(sdk)) => Path::new(&sdk)
			.join("platform-tools")
			.join(format!("adb{}", env::consts::EXE_SUFFIX)),
		(None, None) => "adb".into(),
	}
}

fn run(mut command: Command) -> Result<()> {
	let output = command
		.output()
		.context("adb cannot be run: set ADB or ANDROID_HOME, or put the Android SDK's platform-tools directory on PATH")?;
	let args: Vec<_> = command.get_args().map(OsStr::to_string_lossy).collect();
	ensure!(
		output.status.success(),
		"`adb {}` failed: {}",
		args.join(" "),
		String::from_utf8_lossy(&output.stderr).trim()
	);
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn takes_application_ids_alone() {
		for id in [
			"com.example.app",
			"io.github.namecallfilter.gpui.wasm",
			"com.example.my_app2",
		] {
			assert_eq!(id.parse::<AppId>().unwrap().to_string(), id);
		}
		for id in [
			"app",
			"com..app",
			"com.1app",
			"com.example.app; reboot",
			"com.example.'app'",
		] {
			assert!(id.parse::<AppId>().is_err(), "{id}");
		}
	}

	#[test]
	fn runs_the_adb_that_adb_names_or_else_that_of_android_home_or_else_that_on_the_path() {
		let adb = format!("adb{}", env::consts::EXE_SUFFIX);
		assert_eq!(
			program(Some("/tools/adb".into()), Some("/sdk".into())),
			Path::new("/tools/adb")
		);
		assert_eq!(
			program(None, Some("/sdk".into())),
			Path::new("/sdk/platform-tools").join(adb)
		);
		assert_eq!(program(None, None), Path::new("adb"));
	}

	#[test]
	fn pushes_to_the_device_and_moves_a_whole_copy_into_the_app() {
		let adb = Adb {
			program: "adb".into(),
			serial: Some("emulator-5554".into()),
		};
		let app_id = "com.example.my_app".parse().unwrap();

		let commands = adb.push_commands(&app_id, Path::new("target/my_app.wasm"));

		let commands: Vec<Vec<&OsStr>> = commands
			.iter()
			.inspect(|command| assert_eq!(command.get_program(), "adb"))
			.map(|command| command.get_args().collect())
			.collect();
		let staged = "/data/local/tmp/gpui-com.example.my_app.wasm";
		let install = format!(
			"run-as com.example.my_app sh -c 'mkdir -p files/gpui && cp {staged} files/gpui/dev.wasm.part && mv files/gpui/dev.wasm.part files/gpui/dev.wasm'"
		);
		let remove = format!("rm -f {staged}");
		assert_eq!(commands, [
			vec!["-s", "emulator-5554", "push", "target/my_app.wasm", staged],
			vec!["-s", "emulator-5554", "shell", install.as_str()],
			vec!["-s", "emulator-5554", "shell", remove.as_str()],
		]);
	}
}
