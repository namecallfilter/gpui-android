# gpui-native

Build Android apps in Rust using the [GPUI](https://www.gpui.rs) programming model and native Android views.

The [Hello example](examples/hello/src/lib.rs) uses the
[`components` and `material-symbols` features](examples/hello/Cargo.toml) to display a Material 3 button with an icon.

```rust
Button::filled("say-hello", "Say hello")
    .icon(SEND.svg())
    .button_size(ButtonSize::Medium)
    .on_click(
        cx.listener(|hello, _, _, cx| {
            hello.hellos += 1;
            cx.notify();
        }),
    )
```

gpui-native implements a subset of GPUI 0.2.2. Apps have one window, and some styles have no visible effect yet.
The project is unpublished and the API can change between commits.

## Quick start

Install stable Rust with `rustup`, JDK 17 or later, and the Android SDK with Platform 37 and NDK r28 or later.
Set `ANDROID_HOME` to the SDK directory.

Connect a device or start an emulator running Android 10 (API 29) or later. Clone this repository, then create
and install a counter app from the repository root.

```sh
rustup target add aarch64-linux-android
rustup target add x86_64-linux-android
cargo install cargo-ndk --locked

cargo run -p gpui-native-cli -- new ../my-app
cd ../my-app
cargo test
./gradlew installDebug
```

Open **my-app** and tap **Add one**. The count should change from 0 to 1. The
[counter and its headless test](crates/gpui-native-cli/template/src/lib.rs) are in your app’s `src/lib.rs`.

Gradle builds for `arm64-v8a` and `x86_64` by default. For an `x86_64` emulator, add `-Pabis=x86_64` to skip
the ARM build. On Windows, use `.\gradlew.bat` in place of `./gradlew`.

Keep the checkout in place. The generated app stores its absolute path in `Cargo.toml` and `settings.gradle.kts`
so the Rust engine, Android host and Gradle plugin build from the same commit.

## Architecture

```mermaid
sequenceDiagram
    participant App as gpui-app (Rust)
    participant Host as Android main thread

    Host-)App: Click on “Add one”
    Note over App: Update state<br/>Render and diff
    App-)Host: Binary batch via JNI
    Note over Host: GpuiView (Kotlin)<br/>applies the batch
    Host--)App: Batch applied
    Note over Host: Taffy (Rust)<br/>computes layout
    Note over Host: Android draws<br/>native views
```

When the [Kotlin host](android/host) attaches, the [Rust engine](crates/gpui-native-core) sends the full tree.
Later [batches](crates/gpui-native-wire) carry changes and commands. The host acknowledges each batch after
updating the [layout tree](crates/gpui-native-layout) and native views, before measurement and drawing.

## Documentation

From the repository root, run `cargo doc -p gpui-native --all-features --open` for the API guide, including Cargo
features, GPUI compatibility, the wire protocol and networking.

- [Run an example](examples/README.md), such as the Material 3 catalog, chat app or media player.
- [Write a plugin](plugins/README.md) to embed native views such as a WebView or video player.
- [Browse the fixtures](fixtures) for small apps that test individual features.
- [Run the benchmarks](benchmarks/README.md) to compare gpui-native with Jetpack Compose.
- [Read the contributor guide](AGENTS.md) for the repository layout, local checks and pull request guidelines.

## License

[Apache-2.0](LICENSE). The project includes code adapted from GPUI, Compose Material 3 and graphics-shapes, plus
Google’s Material Symbols.
