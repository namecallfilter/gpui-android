//! `gpui-android new` makes an app of the template in an empty directory, named after it.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn gpui_android(args: &[&OsStr]) -> Output {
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

fn checkout() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(dir: &Path, path: &str) -> String {
	fs::read_to_string(dir.join(path)).expect(path)
}

const TEXT_FILES: [&str; 6] = [
	"Cargo.toml",
	"settings.gradle.kts",
	"app/build.gradle.kts",
	"app/src/androidTest/kotlin/AppTest.kt",
	"app/src/main/AndroidManifest.xml",
	"README.md",
];

#[test]
fn makes_an_app_named_after_its_directory_that_uses_a_checkout() {
	let dir = fresh("new-app").join("my-app");

	let output = gpui_android(&[
		dir.as_os_str(),
		"--gpui-path".as_ref(),
		checkout().as_os_str(),
	]);

	assert!(output.status.success(), "{output:?}");
	let gpui = read(&dir, "Cargo.toml")
		.lines()
		.find_map(|line| line.strip_prefix("gpui = { package = \"gpui-android\", path = \""))
		.and_then(|rest| rest.split_once('"'))
		.map(|(path, _)| PathBuf::from(path))
		.expect("Cargo.toml depends on gpui-android by path");
	assert_eq!(
		gpui.canonicalize().expect("the path exists"),
		checkout()
			.join("crates/gpui-android")
			.canonicalize()
			.expect("the gpui-android crate exists")
	);
	assert!(read(&dir, "Cargo.toml").contains("name = \"my-app\""));
	assert!(read(&dir, "Cargo.toml").contains("[profile.release]"));
	assert!(read(&dir, "settings.gradle.kts").contains("/android/gradle-plugin\")"));
	assert!(read(&dir, "app/build.gradle.kts").contains("applicationId = \"com.example.my_app\""));
	assert!(read(&dir, "app/build.gradle.kts").contains("cargoPackage = \"my-app\""));
	assert!(read(&dir, "app/src/main/AndroidManifest.xml").contains("android:value=\"my_app\""));
	for path in TEXT_FILES {
		assert!(
			!read(&dir, path).contains("{{"),
			"{path} has a placeholder left"
		);
	}
	for path in [
		"gradlew",
		"gradlew.bat",
		"gradle/wrapper/gradle-wrapper.jar",
		"gradle/wrapper/gradle-wrapper.properties",
	] {
		assert!(
			fs::read(dir.join(path)).expect(path)
				== fs::read(checkout().join("android").join(path)).expect(path),
			"{path} is not the checkout's"
		);
	}
}

#[test]
fn makes_an_app_of_the_published_crates_of_its_version_with_the_name_and_id_given() {
	let dir = fresh("published-app").join("game");

	let output = gpui_android(&[
		"--name".as_ref(),
		"my-game".as_ref(),
		"--app-id".as_ref(),
		"org.example.game".as_ref(),
		dir.as_os_str(),
	]);

	assert!(output.status.success(), "{output:?}");
	let version = env!("CARGO_PKG_VERSION");
	assert!(read(&dir, "Cargo.toml").contains(&format!(
		"gpui = {{ package = \"gpui-android\", version = \"{version}\" }}"
	)));
	assert!(read(&dir, "settings.gradle.kts").contains(&format!(
		"id(\"io.github.namecallfilter.gpui\") version \"{version}\""
	)));
	assert!(read(&dir, "app/build.gradle.kts").contains(&format!(
		"implementation(\"io.github.namecallfilter.gpui:host:{version}\")"
	)));
	assert!(read(&dir, "app/build.gradle.kts").contains("applicationId = \"org.example.game\""));
	assert!(read(&dir, "app/build.gradle.kts").contains("cargoPackage = \"my-game\""));
	assert!(
		read(&dir, "app/src/androidTest/kotlin/AppTest.kt")
			.starts_with("package org.example.game\n")
	);
	assert!(read(&dir, "app/src/main/AndroidManifest.xml").contains("android:value=\"my_game\""));
	for path in TEXT_FILES {
		let text = read(&dir, path);
		assert!(
			!text.contains("{{") && !text.contains("path ="),
			"{path} names a checkout"
		);
		assert!(!text.contains("includeBuild"), "{path} names a checkout");
	}
}

#[test]
fn leaves_a_directory_that_is_not_empty_as_it_is() {
	let dir = fresh("not-empty").join("my-app");
	fs::create_dir_all(&dir).expect("the directory is made");
	fs::write(dir.join("notes.txt"), "mine").expect("the file is written");

	let output = gpui_android(&[dir.as_os_str()]);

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

		let output = gpui_android(&[dir.as_os_str()]);

		assert!(!output.status.success(), "{name}: {output:?}");
		assert!(!dir.exists(), "{name}");
	}
}

#[test]
fn takes_no_gpui_path_that_is_not_a_checkout() {
	let dir = fresh("not-a-checkout").join("my-app");

	let output = gpui_android(&[
		dir.as_os_str(),
		"--gpui-path".as_ref(),
		env!("CARGO_MANIFEST_DIR").as_ref(),
	]);

	assert!(!output.status.success(), "{output:?}");
	assert!(!dir.exists());
}
