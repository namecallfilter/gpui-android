//! Stands in for `cargo ndk` in the plugin's tests. It adds its arguments as a line to `args.txt`
//! beside itself, writes the NDK that it is given to `ndk.txt` and, as `cargo ndk` copies what Cargo
//! built, puts a library of the package `-p` names in each `-t` ABI's directory of `-o`.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

fn main() {
	let args: Vec<String> = env::args().skip(1).collect();
	let program = env::current_exe().expect("a program knows its path");
	let log = program.with_file_name("args.txt");
	let mut log = OpenOptions::new().create(true).append(true).open(log).expect("args.txt opens");
	writeln!(log, "{}", args.join(" ")).expect("args.txt is written");
	let ndk = env::var("ANDROID_NDK_HOME").expect("the plugin names the NDK");
	fs::write(program.with_file_name("ndk.txt"), ndk).expect("ndk.txt is written");

	let after = |flag: &str| &args[args.iter().position(|arg| arg == flag).expect(flag) + 1];
	let out = Path::new(after("-o"));
	let library = format!("lib{}.so", after("-p").replace('-', "_"));
	for pair in args.windows(2).filter(|pair| pair[0] == "-t") {
		let abi = out.join(&pair[1]);
		fs::create_dir_all(&abi).expect("the ABI's directory is made");
		fs::write(abi.join(&library), "not an ELF file").expect("the library is written");
	}
}
