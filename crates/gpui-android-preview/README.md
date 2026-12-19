# gpui-android-preview

Render and interact with [gpui-android](https://github.com/namecallfilter/gpui-android) screens on the desktop without an Android device or emulator.

`Preview` runs an app in `TestApp`, lays it out with `gpui-android-layout`, renders the screen to SVG (`Preview::svg`) or PNG (`Preview::png`), exposes the view tree (`Preview::tree`), and replays user actions such as `tap`, `tap_tag`, `tap_text`, `tap_label`, `enter_text`, `submit_text`, and `back`.

## Usage

Add it as a dev-dependency in your app's `Cargo.toml`:

```toml
[dev-dependencies]
gpui-android-preview = "<version>"
```

Use the same release version as [`gpui-android`](https://crates.io/crates/gpui-android) so the wire protocol and layout match.

## Documentation

- [API documentation](https://docs.rs/gpui-android-preview) (includes examples and rendering limitations)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
