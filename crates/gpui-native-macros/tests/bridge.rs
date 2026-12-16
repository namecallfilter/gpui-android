//! The Android host's symbol runs the annotated function.

use std::sync::atomic::{AtomicU32, Ordering};

static RUNS: AtomicU32 = AtomicU32::new(0);

#[gpui_native_macros::main]
fn app() {
	RUNS.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn the_hosts_symbol_runs_the_function() {
	// SAFETY: the attribute on `app` defines this symbol, as a safe function of this signature.
	unsafe extern "Rust" {
		safe fn gpui_native_android_main();
	}

	gpui_native_android_main();

	assert_eq!(RUNS.load(Ordering::Relaxed), 1);
}
