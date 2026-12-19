//! Runs a gpui-android app built for `wasm32-unknown-unknown` on Android, and replaces it with a new
//! build of it while it runs, which keeps what the app keeps with
//! [`SaveState`](gpui::android::SaveState): WASM mode.
//!
//! The app's state, rendering and diffing run in its module, the guest that
//! [`gpui::android::wasm`] describes, in [Wasmi](https://github.com/wasmi-labs/wasmi), an
//! interpreter, which needs no memory that is both writable and executable, as Android's security
//! policy forbids to apps. The rest runs as it does for an app built for Android: Taffy lays the
//! views out in this crate's library, and the Kotlin host shows the views, draws their text in its
//! fonts, renders their SVGs and runs the app's own Android code.
//!
//! # WASM mode
//!
//! The Gradle plugin `io.github.namecallfilter.gpui` puts the debuggable variants of an app in WASM
//! mode when its `gpui` block or a product flavor's says so, or the build is given
//! `-Pgpui.wasm=true`:
//!
//! ```kotlin
//! gpui {
//!     cargoPackage = "my-app"
//!     wasm = true
//! }
//! ```
//!
//! In place of its own library, such a variant packages this crate's, `libgpui_android_wasm.so`,
//! of the Maven artifact `io.github.namecallfilter.gpui:wasm`, which is released with the plugin
//! and which a build from a checkout of gpui-android builds from the checkout. It has the app's
//! module as an asset, which is built from the same crate as its library would be
//! (`cargo build -p my-app --lib --target wasm32-unknown-unknown --release`), and the plugin adds to
//! its manifest what names both:
//!
//! ```xml
//! <meta-data android:name="io.github.namecallfilter.gpui.library" android:value="gpui_android_wasm" />
//! <meta-data android:name="io.github.namecallfilter.gpui.wasm" android:value="my-app.wasm" />
//! ```
//!
//! A variant that is not debuggable is built for Android all the same, and has nothing of WASM
//! mode. As the app starts, the host copies the asset out of the APK and loads it with
//! [`LoadModule`].
//!
//! # Loading a new build
//!
//! A debuggable app loads in its place the module at `files/gpui/dev.wasm` in its data directory,
//! if it was written there after the app was installed, and loads each module that is written
//! there from then on, once the file is closed or moved there. `gpui-android dev` builds the app's
//! module each time a file of its Cargo workspace changes and writes it there, for the app whose
//! application ID its Gradle build files give, with an `applicationIdSuffix` that they give if the
//! app is installed with it, or that `--app-id` names. It builds with the release profile, as the
//! interpreter runs a debug build of the engine slowly, unless `--profile` names another:
//!
//! ```sh
//! # In the app's Android project
//! ./gradlew installDebug -Pgpui.wasm=true
//! # In the app's Cargo workspace, with `cargo install gpui-android-cli`
//! gpui-android dev
//! ```
//!
//! It writes each build with `adb`, as these commands do:
//!
//! ```sh
//! adb push target/wasm32-unknown-unknown/release/my_app.wasm /data/local/tmp/my_app.wasm
//! adb shell run-as com.example.app sh -c 'mkdir -p files/gpui &&
//!     cp /data/local/tmp/my_app.wasm files/gpui/dev.wasm.part &&
//!     mv files/gpui/dev.wasm.part files/gpui/dev.wasm'
//! ```
//!
//! The views are then attached again to the new module's app, whose
//! [`RestoredState`](gpui::android::RestoredState) returns the state that the app before it last
//! kept. A module that cannot be loaded is logged, and the app that runs goes on.
//!
//! # Caveats
//!
//! - The app and its dependencies build for `wasm32-unknown-unknown`, which has no threads, files,
//!   sockets or clock of its own: the background executor runs its tasks on the app's one thread,
//!   and time is the host's. The app asks its Android code for what the platform has, such as HTTP
//!   and web sockets, with a [`HostMethod`](gpui::android::HostMethod) or a
//!   [`HostStream`](gpui::android::HostStream).
//! - The app has none of the device's fonts, clipboard or content files, and the host cannot read
//!   the images that the app has in memory, as [`gpui::android::wasm`] says. Fonts that the app adds
//!   while it runs are not drawn, so it puts them in its assets.
//! - The interpreter runs the app's code several times slower than an app built for Android.
//! - A guest that traps, as it does when it panics, ends the process, as a panic of an app built for
//!   Android does.
//! - Google Play forbids an app to download executable code from anywhere but Google Play, but for
//!   code that runs in an interpreter that reaches Android's APIs indirectly, which itself must not
//!   let the app break Google Play's policies: see its
//!   [Device and Network Abuse policy](https://support.google.com/googleplay/android-developer/answer/16559646).
//!   This crate loads modules from the APK, and from `adb` in a debuggable app alone.

mod guest;
mod runtime;

pub use runtime::{LoadModule, run};

#[cfg(target_os = "android")]
#[gpui::android::main]
fn main() {
	run();
}
