# gpui-android-macros

Procedural attribute macro (`#[gpui::android::main]`) for [gpui-android](https://github.com/namecallfilter/gpui-android), exporting an app's entry point for the Android host and WASM guest runtime.

Apps should depend on [`gpui-android`](https://crates.io/crates/gpui-android) rather than depending on this crate directly; `gpui-android` re-exports the macro as `gpui::android::main`.

- [API documentation](https://docs.rs/gpui-android-macros)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
