//! On desktop the attribute exports nothing, so one binary links several entry points: built, this
//! test has passed.

mod first {
	#[gpui_android_macros::main]
	fn app() {}
}

mod second {
	#[gpui_android_macros::main]
	fn app() {}
}
