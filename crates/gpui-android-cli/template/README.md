# {{name}}

A [gpui-android](https://github.com/namecallfilter/gpui-android) app. `src/lib.rs` is its Rust library and `app/` the
Android app that shows it, which builds the engine and the host from the checkout of gpui-android in `{{gpui}}`. The
`components` and `material-symbols` features of its `gpui` dependency add Material's components and icons, as
`gpui::components` and `gpui::material_symbols`.

Building it needs the Rust targets `aarch64-linux-android` and `x86_64-linux-android`,
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), a JDK, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later.

```sh
cargo test                               # runs the app's headless tests
./gradlew installDebug                   # builds the library and the app and installs it on the connected device
./gradlew installDebug -Pabis=x86_64     # builds the library for an emulator alone
./gradlew connectedDebugAndroidTest      # runs the app's device tests on the connected device
```

The count and the button have test tags, which the headless tests in `src/lib.rs` find them by. The device tests in
`app/src/androidTest` find the same elements by the resource names of their accessibility nodes, with UI Automator's
`By.res("add-one")`, or by their views' tags.
