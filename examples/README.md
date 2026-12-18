# Examples

Six standalone apps, each laid out as `gpui-android new` makes one: `src/lib.rs` is the Rust library, which `cargo test`
tests headless, and `app/` the Android app, which builds the engine and the host from this checkout. Each has a README
of its own.

| App | What it shows |
| --- | --- |
| [`hello`](hello/README.md) | A first app: a greeting and a button in Material 3 Expressive, in the system's colors |
| [`catalog`](catalog/README.md) | Every Material 3 Expressive component, with live demos and a theme inspector |
| [`chat`](chat/README.md) | A messaging app: inbox, threads, a composer with mentions, media, reactions and notifications |
| [`news`](news/README.md) | An adaptive news reader: a feed, a reader with a collapsing hero, and saved stories |
| [`media`](media/README.md) | A podcast and video player with a queue, a now-playing sheet and picture-in-picture |
| [`tracker`](tracker/README.md) | A tracker of sleep, steps and spending: custom charts, a multi-step form and passkeys |

Building them needs the Rust targets `aarch64-linux-android` and `x86_64-linux-android`,
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, named by `ANDROID_HOME` or by
`sdk.dir` in `local.properties`, with an NDK of r28 or later. From the root of the checkout, with `<app>` one of the
names above:

```sh
cargo test -p <app>                                          # the headless tests
android/gradlew -p examples/<app> installDebug               # builds the app and installs it on the connected device
android/gradlew -p examples/<app> installDebug -Pabis=x86_64 # the same, building the library for an emulator alone
```

Each app's id is `io.github.namecallfilter.gpui.example.<app>`.
