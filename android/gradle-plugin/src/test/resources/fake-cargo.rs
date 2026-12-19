//! Stands in for Cargo in the plugin's tests. It adds its arguments as a line to `args.txt` and
//! any `CARGO_PROFILE_RELEASE_*` environment variables to `env.txt` beside itself. As `cargo ndk`,
//! it writes the NDK that it is given to `ndk.txt` and, as `cargo ndk` copies what Cargo built,
//! puts a library of the package `-p` names in each `-t` ABI's directory of `-o`. As `cargo build`,
//! it puts a module of the package `--package` names in `target`, and names it, after one of a
//! dependency, in a message as Cargo writes them.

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

	let mut profile_env: Vec<String> = env::vars()
		.filter(|(key, _)| key.to_ascii_uppercase().starts_with("CARGO_PROFILE_RELEASE_"))
		.map(|(key, value)| format!("{}={value}", key.to_ascii_uppercase()))
		.collect();
	profile_env.sort();
	let env_log = program.with_file_name("env.txt");
	let mut env_log = OpenOptions::new().create(true).append(true).open(env_log).expect("env.txt opens");
	writeln!(env_log, "{}", profile_env.join(" ")).expect("env.txt is written");

	let after = |flag: &str| &args[args.iter().position(|arg| arg == flag).expect(flag) + 1];
	if args[0] == "build" {
		let library = after("--package").replace('-', "_");
		let out = env::current_dir().expect("the build has a directory").join("target/wasm32-unknown-unknown/release");
		fs::create_dir_all(&out).expect("the target directory is made");
		let artifact = |library: &str| {
			let module = out.join(format!("{library}.wasm"));
			fs::write(&module, format!("the module of {library}")).expect("the module is written");
			let module = module.display().to_string().replace('\\', "\\\\");
			println!(r#"{{"reason":"compiler-artifact","target":{{"name":"{library}","kind":["cdylib"]}},"filenames":["{module}"]}}"#);
		};
		artifact("dependency");
		artifact(&library);
		return;
	}

	let ndk = env::var("ANDROID_NDK_HOME").expect("the plugin names the NDK");
	fs::write(program.with_file_name("ndk.txt"), ndk).expect("ndk.txt is written");
	let out = Path::new(after("-o"));
	let library = format!("lib{}.so", after("-p").replace('-', "_"));
	for pair in args.windows(2).filter(|pair| pair[0] == "-t") {
		let abi = out.join(&pair[1]);
		fs::create_dir_all(&abi).expect("the ABI's directory is made");
		fs::write(abi.join(&library), "not an ELF file").expect("the library is written");
	}
}
