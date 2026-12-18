//! Writes `symbols.rs` to `OUT_DIR`: a constant for each symbol of `symbols.tsv`, which `generate.sh` writes.

use std::fmt::Write as _;
use std::path::Path;
use std::{env, fs};

fn main() {
	println!("cargo::rerun-if-changed=symbols.tsv");
	let table = fs::read_to_string("symbols.tsv").expect("the package holds symbols.tsv");
	let mut symbols = String::new();
	for line in table.lines().filter(|line| !line.starts_with('#')) {
		let fields: Vec<&str> = line.split('\t').collect();
		let &[name, view_box, outlined, filled] = fields.as_slice() else {
			panic!("{line:?} is not a name, view box, outlined path and filled path");
		};
		// A Rust name cannot start with a digit, as `10k` does.
		let prefix = if name.starts_with(|c: char| c.is_ascii_digit()) {
			"SYMBOL_"
		} else {
			""
		};
		let constant = name.to_ascii_uppercase();
		let filled = Some(filled).filter(|path| !path.is_empty());
		writeln!(
			symbols,
			"/// The `{name}` symbol.\npub const {prefix}{constant}: Symbol = Symbol {{ name: {name:?}, view_box: {view_box:?}, outlined: {outlined:?}, filled: {filled:?} }};"
		)
		.expect("a String takes any text");
	}
	let out = env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR for a build script");
	fs::write(Path::new(&out).join("symbols.rs"), symbols).expect("Cargo makes OUT_DIR writable");
}
