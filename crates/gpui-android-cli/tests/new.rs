//! `gpui-android new` makes an app of the template in an empty directory, named after it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn gpui_android(args: &[&Path]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_gpui-android"))
		.arg("new")
		.args(args)
		.output()
		.expect("gpui-android runs")
}

fn fresh(name: &str) -> PathBuf {
	let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
	if dir.exists() {
		fs::remove_dir_all(&dir).expect("the last run's directory is removed");
	}
	dir
}

#[test]
fn makes_an_app_named_after_its_directory_that_uses_this_checkout() {
	let dir = fresh("new-app").join("my-app");

	let output = gpui_android(&[&dir]);

	assert!(output.status.success(), "{output:?}");
	let read = |path: &str| fs::read_to_string(dir.join(path)).expect(path);
	let gpui = read("Cargo.toml")
		.lines()
		.find_map(|line| line.strip_prefix("gpui = { package = \"gpui-android\", path = \""))
		.and_then(|rest| rest.split_once('"'))
		.map(|(path, _)| PathBuf::from(path))
		.expect("Cargo.toml depends on gpui-android by path");
	assert_eq!(
		gpui.canonicalize().expect("the path exists"),
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../gpui-android")
			.canonicalize()
			.expect("the gpui-android crate exists")
	);
	assert!(read("Cargo.toml").contains("name = \"my-app\""));
	assert!(read("Cargo.toml").contains("[profile.release]"));
	assert!(read("app/build.gradle.kts").contains("cargoPackage = \"my-app\""));
	assert!(read("app/src/main/AndroidManifest.xml").contains("android:value=\"my_app\""));
	for path in [
		"Cargo.toml",
		"settings.gradle.kts",
		"app/build.gradle.kts",
		"app/src/androidTest/kotlin/AppTest.kt",
		"README.md",
	] {
		assert!(!read(path).contains("{{"), "{path} has a placeholder left");
	}
	assert!(dir.join("gradle/wrapper/gradle-wrapper.jar").is_file());
}

#[test]
fn leaves_a_directory_that_is_not_empty_as_it_is() {
	let dir = fresh("not-empty").join("my-app");
	fs::create_dir_all(&dir).expect("the directory is made");
	fs::write(dir.join("notes.txt"), "mine").expect("the file is written");

	let output = gpui_android(&[&dir]);

	assert!(!output.status.success(), "{output:?}");
	assert_eq!(
		fs::read_dir(&dir).expect("the directory is read").count(),
		1
	);
}

#[test]
fn takes_no_name_that_is_not_a_cargo_package_and_a_java_package() {
	for name in ["1app", "my app", "my.app"] {
		let dir = fresh("bad-name").join(name);

		let output = gpui_android(&[&dir]);

		assert!(!output.status.success(), "{name}: {output:?}");
		assert!(!dir.exists(), "{name}");
	}
}
