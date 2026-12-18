# gpui-android

[![crates.io](https://img.shields.io/crates/v/gpui-android.svg)](https://crates.io/crates/gpui-android)
[![docs.rs](https://img.shields.io/docsrs/gpui-android)](https://docs.rs/gpui-android)
[![Maven Central](https://img.shields.io/maven-central/v/io.github.namecallfilter.gpui/host)](https://central.sonatype.com/namespace/io.github.namecallfilter.gpui)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

Build Android apps in Rust using the [GPUI](https://www.gpui.rs) programming model and native Android views.

The [Hello example](examples/hello/src/lib.rs) registers its entry point with `#[gpui::android::main]` and uses the
[`components` and `material-symbols` features](examples/hello/Cargo.toml) to display a Material 3 button with an icon.

```rust
Button::filled("say-hello", "Say hello")
    .icon(SEND.svg())
    .button_size(ButtonSize::Medium)
    .on_click(cx.listener(|hello, _, _, cx| {
        hello.hellos += 1;
        cx.notify();
    }))
```

gpui-android implements a subset of GPUI 0.3.0. Some styles have no visible effect yet.
Until version 1.0, the API and wire format can change between minor versions.

## Quick start

Install stable Rust with `rustup`, JDK 17 or later, and the Android SDK with Platform 37 and NDK r28 or later.
Set `ANDROID_HOME` to the SDK directory, connect a device or start an emulator running Android 10 (API 29) or later,
and install the Android Rust targets and `cargo-ndk`:

```sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
```

### From crates.io and Maven Central

Depend on `gpui-android` as `gpui` in `Cargo.toml` (so GPUI imports and macros resolve), build a `cdylib`, and mark
`main` with `#[gpui::android::main]`:

```toml
[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
gpui = { package = "gpui-android", version = "0.4", features = ["components"] }
```

In your Android build, enable `mavenCentral()` in `settings.gradle.kts` (including under `pluginManagement` so Gradle
resolves the `io.github.namecallfilter.gpui` plugin), declare the plugin in the root `build.gradle.kts` so its bundled
Android Gradle plugin is on the classpath, and apply it alongside the host dependency in `app/build.gradle.kts`:

```kotlin
// settings.gradle.kts
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
```

```kotlin
// build.gradle.kts
plugins {
    id("io.github.namecallfilter.gpui") version "0.4.2" apply false
}
```

```kotlin
// app/build.gradle.kts
plugins {
    id("com.android.application")
    id("io.github.namecallfilter.gpui")
}

gpui {
    cargoPackage = "my-app"
}

dependencies {
    implementation("io.github.namecallfilter.gpui:host:0.4.2")
}
```

In `app/src/main/AndroidManifest.xml`, point `<meta-data android:name="io.github.namecallfilter.gpui.library" ... />`
at your library name (`my_app` for `my-app`) and declare `io.github.namecallfilter.gpui.GpuiActivity` as your launcher
activity (see the [template manifest](crates/gpui-android-cli/template/app/src/main/AndroidManifest.xml)).

First-party plugins (`gpui-android-video` / `io.github.namecallfilter.gpui:video` and `gpui-android-webview` /
`io.github.namecallfilter.gpui:webview`) are published under the same version. The Rust crates and the Android host
must come from the same release so their wire protocol versions match.

To load each new build into the running app, install a debug build in [WASM mode](crates/gpui-android-wasm/src/lib.rs)
with `./gradlew installDebug -Pgpui.wasm=true` (or `wasm = true` in the `gpui` block), and run `gpui-android dev`. The
plugin then builds the app for `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`) and packages it
with the interpreter from `io.github.namecallfilter.gpui:wasm`. Release builds stay native.

### Scaffold from a local checkout

To try gpui-android from a local clone, scaffold and install a counter app from the repository root:

```sh
cargo run -p gpui-android-cli -- new ../my-app
cd ../my-app
cargo test
./gradlew installDebug
```

Open **my-app** and tap **Add one**. The count should change from 0 to 1. The
[counter and its headless test](crates/gpui-android-cli/template/src/lib.rs) are in your app's `src/lib.rs`.

Gradle builds for `arm64-v8a` and `x86_64` by default. For an `x86_64` emulator, add `-Pabis=x86_64` to skip
the ARM build. On Windows, use `.\gradlew.bat` in place of `./gradlew`.

Keep the checkout in place. The generated app stores its absolute path in `Cargo.toml` and `settings.gradle.kts`
so the Rust engine, Android host and Gradle plugin build from the same commit.

## Architecture

```mermaid
sequenceDiagram
    participant App as gpui-app (Rust)
    participant Host as Android main thread

    Host-)App: Click on "Add one"
    Note over App: Update state<br/>Render and diff
    App-)Host: Binary batch via JNI
    Note over Host: Bridge.nativeApply updates Taffy<br/>GpuiView updates View tree
    Host--)App: Batch applied
    Note over Host: Taffy computes layout<br/>Android lays out and draws Views
```

When the [Kotlin host](android/host) attaches, the [Rust engine](crates/gpui-android-core) sends the full tree;
subsequent [batches](crates/gpui-android-wire) carry incremental diffs and commands verified against a matching
`WIRE_VERSION` between Rust and host. Applying a batch updates both the Rust [Taffy layout tree](crates/gpui-android-layout)
(`Bridge.nativeApply`) and the Kotlin `View` tree before acknowledging the batch (`Bridge.nativeApplied`) and running
measure, layout, and draw.

Scrolling (`RecyclerView` / `ScrollNode`), transitions, and `DrivenValue` gestures and animations run directly on
Android's main thread without round-tripping to Rust every frame. One app can render either a single full-screen
`GpuiActivity` or multiple independent `GpuiView` windows embedded in an existing Android or Compose UI.

## Documentation

Read the API guide at [docs.rs/gpui-android](https://docs.rs/gpui-android) for Cargo features, GPUI compatibility, the
wire protocol, and networking (or run `cargo doc -p gpui-android --all-features --open` from a checkout for offline
docs).

- [Run an example](examples/README.md), such as the Material 3 catalog, chat app or media player.
- [Write a plugin](plugins/README.md) to embed native views such as a WebView or video player.
- [Run an app in WASM mode](crates/gpui-android-wasm/src/lib.rs), built for `wasm32-unknown-unknown` and run in an
  interpreter, to load each new build into the running app with `gpui-android dev`.
- [Browse the fixtures](fixtures) for small apps that test individual features.
- [Run the benchmarks](benchmarks/README.md) to compare gpui-android with Jetpack Compose.
- [Read the contributor guide](AGENTS.md) for the repository layout, local checks and pull request guidelines.

## License

[Apache-2.0](LICENSE). The project includes code adapted from GPUI, Compose Material 3 and graphics-shapes, plus
Google's Material Symbols.
