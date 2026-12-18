//! Waits for the files of a directory to change, by reading them again and again.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io, thread};

/// How often the files are read. They have settled once they stay as they are from one read to the
/// next, as they do once an editor or `git` has written them all.
const POLL: Duration = Duration::from_millis(250);

/// The files of a directory, which it waits to change.
#[derive(Debug)]
pub struct Watch {
	root: PathBuf,
	/// The files as they were when they last settled.
	settled: Snapshot,
	/// The files as they were when last read, if they differ from `settled`.
	changed: Option<Snapshot>,
}

impl Watch {
	pub fn new(root: PathBuf) -> io::Result<Self> {
		let settled = Snapshot::take(&root)?;
		Ok(Self {
			root,
			settled,
			changed: None,
		})
	}

	pub fn root(&self) -> &Path {
		&self.root
	}

	/// The files as they were when they last settled, but those in hidden directories and in
	/// directories named `target` or `build`, which Cargo and Gradle write to.
	pub fn files(&self) -> impl Iterator<Item = &Path> {
		self.settled.modified.keys().map(PathBuf::as_path)
	}

	/// Waits for the files to change and then settle.
	pub fn wait(&mut self) -> io::Result<()> {
		loop {
			thread::sleep(POLL);
			if self.settle(Snapshot::take(&self.root)?) {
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

/// When each file of a directory was last modified.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
	modified: BTreeMap<PathBuf, SystemTime>,
}

impl Snapshot {
	fn take(root: &Path) -> io::Result<Self> {
		let mut modified = BTreeMap::new();
		let mut dirs = vec![root.to_owned()];
		while let Some(dir) = dirs.pop() {
			let Some(entries) = unless_removed(fs::read_dir(dir))? else {
				continue;
			};
			for entry in entries {
				let entry = entry?;
				let Some(metadata) = unless_removed(entry.metadata())? else {
					continue;
				};
				if !metadata.is_dir() {
					modified.insert(entry.path(), metadata.modified()?);
				} else if watched(&entry.file_name()) {
					dirs.push(entry.path());
				}
			}
		}
		Ok(Self { modified })
	}
}

fn watched(dir: &OsStr) -> bool {
	!(dir.as_encoded_bytes().starts_with(b".") || dir == "target" || dir == "build")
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
	fn watches_the_files_that_cargo_and_gradle_do_not_write() {
		let root = env::temp_dir().join(format!("gpui-android-cli-watch-{}", process::id()));
		for file in [
			"Cargo.toml",
			"src/lib.rs",
			"app/src/main/AndroidManifest.xml",
			"target/wasm32-unknown-unknown/release/my_app.wasm",
			"app/build/outputs/apk/debug/app-debug.apk",
			".git/HEAD",
			".gradle/file-system.probe",
		] {
			let file = root.join(file);
			fs::create_dir_all(file.parent().unwrap()).unwrap();
			fs::write(file, "").unwrap();
		}

		let watch = Watch::new(root.clone()).unwrap();

		let files: Vec<&Path> = watch
			.files()
			.map(|file| file.strip_prefix(&root).unwrap())
			.collect();
		assert_eq!(files, [
			Path::new("Cargo.toml"),
			Path::new("app/src/main/AndroidManifest.xml"),
			Path::new("src/lib.rs"),
		]);
		fs::remove_dir_all(root).unwrap();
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
			root: PathBuf::new(),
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
