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
gpui = { package = "gpui-android", version = "0.9", features = ["components"] }
```

In your Android build, enable `mavenCentral()` in `settings.gradle.kts` (including under `pluginManagement` so Gradle
resolves the `io.github.namecallfilter.gpui` plugin), declare the plugin in the root `build.gradle.kts` next to the
Android Gradle plugin (9.2 or later) and the Kotlin Gradle plugin (2.4.10 or later, which Coil in the host's API needs),
and apply it alongside the host dependency in `app/build.gradle.kts`:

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
    id("com.android.application") version "9.2.0" apply false
    id("org.jetbrains.kotlin.android") version "2.4.10" apply false
    id("io.github.namecallfilter.gpui") version "0.9.0" apply false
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
    implementation("io.github.namecallfilter.gpui:host:0.9.0")
}
```

In `app/src/main/AndroidManifest.xml`, point `<meta-data android:name="io.github.namecallfilter.gpui.library" ... />`
at your library name (`my_app` for `my-app`) and declare `io.github.namecallfilter.gpui.GpuiActivity` as your launcher
activity (see the [template manifest](crates/gpui-android-cli/template/app/src/main/AndroidManifest.xml)).

The `gpui` block, which build types and product flavors also have, takes more Cargo settings, such as `workingDir`,
`abis`, `profile`, `features` and `extraCargoArgs`, which
[`GpuiExtension`](android/gradle-plugin/src/main/kotlin/io/github/namecallfilter/gpui/gradle/GpuiPlugin.kt) lists.

First-party plugins (`gpui-android-video` / `io.github.namecallfilter.gpui:video` and `gpui-android-webview` /
`io.github.namecallfilter.gpui:webview`) are published under the same version. The Rust crates and the Android host
must come from the same release so their wire protocol versions match.

To load each new build into the running app, install a debug build in [WASM mode](crates/gpui-android-wasm/src/lib.rs)
with `./gradlew installDebug -Pgpui.wasm=true` (or `wasm = true` in the `gpui` block), and run `gpui-android dev`. The
plugin then builds the app for `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`) and packages it
with the interpreter from `io.github.namecallfilter.gpui:wasm`. Release builds stay native.

### Scaffold an app

`gpui-android new` makes a counter app that uses the crates, the host and the Gradle plugin of its own version:

```sh
cargo install gpui-android-cli
gpui-android new my-app
cd my-app
cargo test
./gradlew installDebug
```

To try gpui-android from a local clone, scaffold it from the repository root with `--gpui-path`, which builds the engine,
the host and the Gradle plugin from the checkout:

```sh
cargo run -p gpui-android-cli -- new ../my-app --gpui-path .
```

Open **my-app** and tap **Add one**. The count should change from 0 to 1. The
[counter and its headless test](crates/gpui-android-cli/template/src/lib.rs) are in your app's `src/lib.rs`.

Gradle builds for `arm64-v8a` and `x86_64` by default. For an `x86_64` emulator, add `-Pabis=x86_64` to skip
the ARM build. On Windows, use `.\gradlew.bat` in place of `./gradlew`.

Keep the checkout in place. An app made with `--gpui-path` stores its absolute path in `Cargo.toml` and
`settings.gradle.kts` so the Rust engine, Android host and Gradle plugin build from the same commit.

## Architecture

```mermaid
flowchart TB
    subgraph rust["Rust App Thread (gpui-app: elevated priority + ADPF)"]
        views["App Views & Material 3 Components (gpui-android, gpui-android-components, gpui-android-material-symbols)"]
        reconciler["Reconciler & Element Tree (gpui-android-core)"]
        wire["Incremental Binary Wire Batches (gpui-android-wire)"]
        wasm["Optional Debug WASM Mode (gpui-android-wasm)"]
        views --> reconciler --> wire
        wasm -.->|"debug hot reload"| wire
    end

    subgraph boundary["JNI / Zero-Copy Boundary (Bridge)"]
        batches["Zero-Copy DirectByteBuffer Batches (Rust to Host)"]
        layout["SoA Taffy Layout Engine (gpui-android-layout + MeasureCache)"]
        frames["Shared Direct FloatBuffer (computed frames[])"]
        events["Host Events: input, scroll, list, lifecycle (Host to Rust)"]
        layout --> frames
    end

    subgraph host["Android Main Thread (android/host: GpuiView / GpuiActivity)"]
        apply["Single-Pass Batch Apply"]
        hybrid["Hybrid Rendering: FlatLayer / RenderNode visual subtrees + native Android Views & RecyclerView + TalkBack FlatAccessibilityProvider"]
        hostdriven["Zero-Rust-Turn Host Paths: scrolling, DrivenValue gestures & springs, transitions"]
        plugins["Native Plugins: video, webview, custom NativeSlotView"]
        apply --> hybrid
        apply --> hostdriven
        apply --> plugins
    end

    wire --> batches --> apply
    apply -->|"nativeApply / nativeLayout"| layout
    frames --> hybrid
    hybrid --> events
    hostdriven -.->|"state sync"| events
    plugins --> events
    events --> reconciler
```

The [Rust engine](crates/gpui-android-core) runs app state, rendering, and tree diffing on a dedicated `gpui-app`
thread (with `ANDROID_PRIORITY_DISPLAY` priority and an ADPF `PerformanceHintSession` on supported devices, or inside a
[Wasmi](crates/gpui-android-wasm) interpreter during debug WASM hot reload). On attach, it encodes the full tree;
subsequent [wire batches](crates/gpui-android-wire) carry incremental diffs verified against a matching `WIRE_VERSION`
in pooled, zero-copy `DirectByteBuffer`s.

On the Android main thread, the [Kotlin host](android/host) (`GpuiView` / `GpuiActivity`) applies each batch in a
single pass: `Bridge.nativeApply` updates the Rust [SoA Taffy layout tree](crates/gpui-android-layout) (backed by
`MeasureCache`), the host updates its hybrid UI tree, and `Bridge.nativeApplied` returns the batch buffer to the pool.
Non-interactive visual subtrees draw flat through `FlatLayer` / `RenderNode` with virtual TalkBack nodes via
`FlatAccessibilityProvider`, while interactive widgets, text input, `RecyclerView` lists, and
[native plugins](plugins/README.md) (`video`, `webview`, custom `NativeSlotView`) remain real Android `View`s. During
measure, `Bridge.nativeLayout` writes computed `frames[]` into a shared direct `FloatBuffer` without per-node JNI
calls.

Scrolling (`RecyclerView` / `ScrollNode`), transitions, and `DrivenValue` gestures and spring animations run directly
on Android's main thread with zero Rust turns per frame. One app can host a full-screen `GpuiActivity` or embed
multiple independent `GpuiView` windows inside an existing Android or Compose UI.

## Benchmarks

Measured with [Jetpack Macrobenchmark](benchmarks/README.md) on two release apps drawing the same screens (60-story
News feed and Chat with attachment sheet) with R8 and refreshed baseline profiles on a **Pixel 11 Pro** (Android 17,
120 Hz, `arm64-v8a`, medians of 10 iterations; 9 recorded for warm News):

| Benchmark / Metric | gpui-android | Jetpack Compose |
| --- | --- | --- |
| News cold startup (TTFD) | 207.6 ms | 226.8 ms |
| News warm startup (TTFD) | 46.5 ms | 53.6 ms |
| `flingFeed` frame CPU P50 / P99 | 4.0 / 9.4 ms | 4.3 / 7.4 ms |
| `flingFeed` main-thread `doFrame` avg / `Record View#draw()` | 1.3 ms / 0.16 ms | 1.3 ms / 0.26 ms |
| `flingFeed` jank | 0.0% | 0.0% |
| `dragSheet` main-thread `doFrame` avg | 0.7 ms | 1.5 ms |
| `dragSheet` main-thread updates (per run) | 0 `gpui:apply` (0.0 ms) | 218 recompositions (36.3 ms) |
| `dragSheet` frame CPU P50 / P99, jank | 4.1 / 7.3 ms, 0.0% | 3.6 / 6.9 ms, 0.0% |
| `typeAndSend` frame CPU P50 / P99, jank | 3.2 / 6.3 ms, 0.0% | 3.1 / 5.9 ms, 0.0% |
| News APK — total (Dex / Native `arm64-v8a`) | 4.44 MB (1.33 / 2.46 MB) | 2.68 MB (2.23 / 0.01 MB) |
| News memory — PSS (Graphics in PSS) | 163.2 MB (121.6 MB) | 157.4 MB (122.6 MB) |
| News Android `View`s in window | 35 | 8 |

Both apps hold 0.0% median jank across scroll, sheet drag, and chat typing. `gpui-android` achieves faster News TTFD
and runs sheet-drag frames on the main thread with no `gpui:apply` batches, while Compose has a smaller APK (no native
engine `.so`), lower `flingFeed` P99 frame CPU (7.4 vs 9.4 ms), and lower `typeAndSend` `inputToDrawMs` (P50 4.8 vs
11.7 ms, as Rust state updates cross the `gpui-app` thread). See [benchmarks/README.md](benchmarks/README.md) for full
methodology, Greeting startup, `frameOverrunMs`, `inputToDrawMs` percentiles, and Perfetto trace breakdowns.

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
