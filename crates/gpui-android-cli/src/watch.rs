//! Waits for the files of directories to change, by reading them again and again.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io, thread};

/// How often the files are read. They have settled once they stay as they are from one read to the
/// next, as they do once an editor or `git` has written them all.
const POLL: Duration = Duration::from_millis(250);

/// The files of directories, which it waits to change.
#[derive(Debug)]
pub struct Watch {
	roots: Vec<PathBuf>,
	/// The files and directories that are left out.
	ignored: Vec<PathBuf>,
	/// The files as they were when they last settled.
	settled: Snapshot,
	/// The files as they were when last read, if they differ from `settled`.
	changed: Option<Snapshot>,
}

impl Watch {
	pub fn new(roots: Vec<PathBuf>, ignored: Vec<PathBuf>) -> io::Result<Self> {
		let settled = Snapshot::take(&roots, &ignored)?;
		Ok(Self {
			roots,
			ignored,
			settled,
			changed: None,
		})
	}

	pub fn roots(&self) -> &[PathBuf] {
		&self.roots
	}

	/// The files as they were when they last settled, but those in hidden directories and in
	/// directories named `target` or `build`, which Cargo and Gradle write to, the Kotlin, XML and
	/// Markdown files, which no module is built from, and those that are ignored.
	pub fn files(&self) -> impl Iterator<Item = &Path> {
		self.settled.modified.keys().map(PathBuf::as_path)
	}

	/// Waits for the files to change and then settle.
	pub fn wait(&mut self) -> io::Result<()> {
		loop {
			thread::sleep(POLL);
			if self.settle(Snapshot::take(&self.roots, &self.ignored)?) {
				return Ok(());
			}
		}
	}

	/// Takes the files as they are now, and returns whether they have changed and then settled.
	fn settle(&mut self, now: Snapshot) -> bool {
		if self.changed.as_ref() == Some(&now) {
			self.changed = None;
			self.settled = now;
			true
		} else {
			self.changed = (now != self.settled).then_some(now);
			false
		}
	}
}

/// When each file of directories was last modified.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
	modified: BTreeMap<PathBuf, SystemTime>,
}

impl Snapshot {
	fn take(roots: &[PathBuf], ignored: &[PathBuf]) -> io::Result<Self> {
		let mut modified = BTreeMap::new();
		let mut dirs = roots.to_vec();
		while let Some(dir) = dirs.pop() {
			let Some(entries) = unless_removed(fs::read_dir(dir))? else {
				continue;
			};
			for entry in entries {
				let entry = entry?;
				let path = entry.path();
				if ignored.contains(&path) {
					continue;
				}
				let Some(metadata) = unless_removed(entry.metadata())? else {
					continue;
				};
				if !metadata.is_dir() {
					if watched_file(&path) {
						modified.insert(path, metadata.modified()?);
					}
				} else if watched_dir(&entry.file_name()) {
					dirs.push(path);
				}
			}
		}
		Ok(Self { modified })
	}
}

fn watched_dir(dir: &OsStr) -> bool {
	!(dir.as_encoded_bytes().starts_with(b".") || dir == "target" || dir == "build")
}

fn watched_file(file: &Path) -> bool {
	!file
		.extension()
		.is_some_and(|extension| ["kt", "xml", "md"].iter().any(|other| extension == *other))
}

// A file can be removed between listing its directory and reading it, as an editor's temporary
// file is.
fn unless_removed<T>(result: io::Result<T>) -> io::Result<Option<T>> {
	match result {
		Ok(value) => Ok(Some(value)),
		Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
		Err(error) => Err(error),
	}
}

#[cfg(test)]
mod tests {
	use std::{env, process};

	use super::*;

	#[test]
	fn watches_the_files_of_each_root_that_a_module_can_be_built_from_but_those_ignored() {
		let base = env::temp_dir().join(format!("gpui-android-cli-watch-{}", process::id()));
		for file in [
			"my-app/Cargo.toml",
			"my-app/README.md",
			"my-app/src/lib.rs",
			"my-app/app/build.gradle.kts",
			"my-app/app/src/main/AndroidManifest.xml",
			"my-app/app/src/main/kotlin/App.kt",
			"my-app/assets/model.bin",
			"my-app/target/wasm32-unknown-unknown/release/my_app.wasm",
			"my-app/app/build/outputs/apk/debug/app-debug.apk",
			"my-app/.git/HEAD",
			"my-app/.gradle/file-system.probe",
			"widgets/src/lib.rs",
		] {
			let file = base.join(file);
			fs::create_dir_all(file.parent().unwrap()).unwrap();
			fs::write(file, "").unwrap();
		}

		let watch = Watch::new(vec![base.join("my-app"), base.join("widgets")], vec![
			base.join("my-app/assets"),
		])
		.unwrap();

		let files: Vec<&Path> = watch
			.files()
			.map(|file| file.strip_prefix(&base).unwrap())
			.collect();
		assert_eq!(files, [
			Path::new("my-app/Cargo.toml"),
			Path::new("my-app/app/build.gradle.kts"),
			Path::new("my-app/src/lib.rs"),
			Path::new("widgets/src/lib.rs"),
		]);
		fs::remove_dir_all(base).unwrap();
	}

	#[test]
	fn settles_once_the_files_stop_changing() {
		let saved = |second| Snapshot {
			modified: BTreeMap::from([(
				PathBuf::from("src/lib.rs"),
				SystemTime::UNIX_EPOCH + Duration::from_secs(second),
			)]),
		};
		let mut watch = Watch {
			roots: Vec::new(),
			ignored: Vec::new(),
			settled: saved(0),
			changed: None,
		};

		assert!(!watch.settle(saved(0)), "nothing changed");
		assert!(!watch.settle(saved(1)), "saved");
		assert!(!watch.settle(saved(2)), "saved again");
		assert!(watch.settle(saved(2)), "settled");
		assert!(!watch.settle(saved(2)), "nothing changed since");
		assert!(!watch.settle(saved(3)), "saved");
		assert!(!watch.settle(saved(2)), "undone");
		assert!(!watch.settle(saved(2)), "as it was when it settled");
	}
}
