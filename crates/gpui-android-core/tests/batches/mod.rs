//! The batches a test app submitted, as the tests that compare whole batches read them.

use gpui::android::TestApp;
use gpui_android_wire::{Batch, Op};

/// The ops of each batch submitted since the last call, but those that give the system bars their
/// icons, which each host is sent as it attaches and `system_bars.rs` reads.
pub fn batches(app: &mut TestApp) -> Vec<Vec<String>> {
	let ops = |bytes: &Vec<u8>| {
		let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
		batch
			.ops()
			.filter(|op| !matches!(op, Op::SetSystemBarIcons { .. }))
			.map(|op| format!("{op:?}"))
			.collect()
	};
	app.take_batches().iter().map(ops).collect()
}
