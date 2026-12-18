# gpui-android-wire

Binary wire protocol shared between the [gpui-android](https://github.com/namecallfilter/gpui-android) Rust engine and its Android host.

Apps should depend on [`gpui-android`](https://crates.io/crates/gpui-android) rather than using this crate directly, except in headless tests that parse and inspect batches emitted by `gpui::android::TestApp` (via the `test-support` feature of `gpui-android`).

- [API documentation](https://docs.rs/gpui-android-wire)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
