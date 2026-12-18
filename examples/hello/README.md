# hello

A first gpui-android app: a greeting in Material 3 Expressive, drawn edge to edge in the system's colors, light or dark
as the system is, with a button that says hello and counts how many times it has.

It is laid out as `gpui-android new` makes an app: `src/lib.rs` is its Rust library, `tests/` its headless tests, and
`app/` the Android app that shows it, which builds the engine and the host from this checkout. The `components` and
`material-symbols` features of its `gpui` dependency add Material's components and icons, as `gpui::components` and
`gpui::material_symbols`.

Building it needs the Rust targets `aarch64-linux-android` and `x86_64-linux-android`,
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p hello                                                  # runs the headless tests
android/gradlew -p examples/hello installDebug                       # builds the app and installs it on the connected device
android/gradlew -p examples/hello installDebug -Pabis=x86_64         # builds the library for an emulator alone
```

The app's id is `io.github.namecallfilter.gpui.example.hello`.
