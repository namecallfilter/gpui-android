# Material 3 catalog

Every Material 3 Expressive component in gpui-android, live. The home screen lists them by category, and a search bar
and a row of category chips filter them. A card opens the component's screen of interactive demos, which back and
Android's predictive back gesture leave. The tune icon in each top app bar opens the theme inspector, which sets the
app light, dark or as the system is, its colors dynamic or from a seed palette, and the size of its type, and shows the
layout direction and font scale the system gives the app.

`src/lib.rs` is the app's Rust library, and `app/` the Android app that shows it, which builds the engine and the host
from this checkout. The demos are in `src/demos/`, one file for each component's screen.

Building it needs the Rust target `x86_64-linux-android` for an emulator or `aarch64-linux-android` for a device,
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p catalog                                               # runs the headless tests
android/gradlew -p examples/catalog installDebug -Pabis=x86_64      # builds and installs it on an emulator
android/gradlew -p examples/catalog installDebug                    # builds it for every ABI
```

The headless tests drive the catalog through what it sends the host: a card opens its screen and back returns home,
the search field and the chips narrow the cards, and the theme inspector sets the app dark, light and seeded.
