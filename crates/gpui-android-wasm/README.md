# gpui-android-wasm

WASM-mode runtime for [gpui-android](https://github.com/namecallfilter/gpui-android): runs an app compiled for `wasm32-unknown-unknown` inside a [Wasmi](https://github.com/wasmi-labs/wasmi) interpreter on Android and hot-reloads new builds in place while preserving `SaveState`.

## Usage

Most apps do not depend on this crate in `Cargo.toml`. Instead, enable WASM mode through the `io.github.namecallfilter.gpui` Gradle plugin, which automatically packages the prebuilt `io.github.namecallfilter.gpui:wasm` Maven artifact into debuggable builds (release builds stay native):

```sh
rustup target add wasm32-unknown-unknown
./gradlew installDebug -Pgpui.wasm=true
```

Or enable it in `app/build.gradle.kts`:

```kotlin
gpui {
    cargoPackage = "my-app"
    wasm = true
}
```

Use `gpui-android dev` to rebuild the guest module on changes and push it to the running debug app over `adb`.

## Documentation

- [API documentation](https://docs.rs/gpui-android-wasm) (setup, hot-reload flow, and WASM caveats)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
