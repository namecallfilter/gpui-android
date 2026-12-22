//! [GPUI](https://www.gpui.rs)'s API shape for Android, rendered with real Android views: the
//! crate that an app depends on.
//!
//! The app's state, rendering and diffing run in Rust on a thread of their own, `gpui-app`. Each
//! render's changes cross to Android's main thread as one batch, which the host applies to real
//! `View`s, lays out and draws. Neither thread waits for the other, so a slow render costs the app
//! thread time, not frames.
//!
//! The app names the crate `gpui`, as GPUI's own crate is named, so that GPUI's `use` lines work,
//! and so does the code that the derive macros and [`actions!`] write, which names `gpui`:
//!
//! ```toml
//! [dependencies]
//! gpui = { package = "gpui-android", version = "0.9", features = ["components"] }
//!
//! [dev-dependencies]
//! gpui = { package = "gpui-android", version = "0.9", features = ["test-support"] }
//! ```
//!
//! # Quick start
//!
//! Building an app needs the Rust targets `aarch64-linux-android` and `x86_64-linux-android`,
//! [`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK with an
//! NDK of r28 or later, named by `ANDROID_HOME` or by `sdk.dir` in `local.properties`.
//! `gpui-android new` makes an app that uses the engine, the host and the Gradle plugin of its own
//! version, or, with `--gpui-path`, builds them from a checkout of gpui-android:
//!
//! ```sh
//! rustup target add aarch64-linux-android x86_64-linux-android
//! cargo install cargo-ndk gpui-android-cli
//! gpui-android new my-app
//! cd my-app
//! cargo test               # the app's headless tests
//! ./gradlew installDebug   # builds the library and the app, and installs it on the connected device
//! ```
//!
//! The app's library is a `cdylib` whose `main` runs the [`Application`], and
//! [`#[gpui::android::main]`](android::main) makes `main` the entry point that the host calls:
//!
//! ```no_run
//! use gpui::prelude::*;
//! use gpui::{Application, Window, WindowOptions, div};
//!
//! struct Hello;
//!
//! impl Render for Hello {
//! 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
//! 		div().size_full().child("Hello, Android")
//! 	}
//! }
//!
//! #[gpui::android::main]
//! fn main() {
//! 	Application::new().run(|cx| {
//! 		cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hello))
//! 			.expect("the app has no window yet");
//! 	});
//! }
//! ```
//!
//! The repository's `examples/` has six standalone apps, and `fixtures/` a test app for each
//! feature of the engine.
//!
//! # Features
//!
//! The crate re-exports the engine, the `gpui-android-core` crate, whole. Its features add the
//! crates that are built on the engine's public API alone, each as a module:
//!
//! - `components`: `gpui::components`, the Material 3 Expressive components of
//!   `gpui-android-components`.
//! - `material-symbols`: `gpui::material_symbols`, the Material Symbols of
//!   `gpui-android-material-symbols`, built into the app's library.
//! - `test-support`: `gpui::android::TestApp`, a headless app whose batches a test reads back.
//!
//! # Compatibility with GPUI
//!
//! The API follows GPUI 0.3.0. An API that is not implemented is absent, so code that uses it
//! fails to compile rather than doing nothing, but for the styles below that have no effect yet,
//! and what a canvas's [`Window::paint_quad`] ignores.
//! [`api/gpui/differences.txt`](https://github.com/namecallfilter/gpui-android/blob/master/api/gpui/differences.txt)
//! names each item of GPUI 0.3.0's public API that is absent or different here, with the reason:
//! desktop only, different on Android, replaced by what it names, or not ported yet, with its
//! issue. CI fails while an item is absent or different and not in it.
//!
//! - **The same:** the geometry, color and style value types, [`Styled`] and its helper methods,
//!   entities, events and globals, actions and key bindings, the tab order and animations have
//!   GPUI's names and signatures, but for the items that the list names.
//! - **Accepted, with no effect yet:** these style methods compile and are stored in the style,
//!   but the host is sent nothing for them: `border_dashed`, `cursor` and each `cursor_*` method,
//!   the `font_fallbacks` of a font, a shadow whose `BoxShadow::inset` is true and
//!   `scrollbar_width`
//!   ([#899](https://github.com/namecallfilter/gpui-android/issues/899)).
//! - **Different:** an element becomes an Android view, not painted quads, so there is no
//!   `paint` or `Scene`, and [`canvas`] (or [`android::driven_canvas`]) is the only custom drawing.
//!   Its [`Window::paint_quad`] draws a dashed border solid. The lengths of a [`pattern_slash`]
//!   and of a [`checkerboard`] are in dp, as every length is, where GPUI's are in the screen's own
//!   pixels.
//!   A canvas is an [`InteractiveElement`], which GPUI's is not, so it takes listeners as a div
//!   does. [`Element`] is sealed: an app composes with [`RenderOnce`] and views rather than writing an
//!   element. [`Application::new`] takes no platform, as it builds the app for the host that the
//!   calling thread is connected to. A window is what a `GpuiView` of the host shows, so
//!   [`App::open_window`] returns it at once rather than as a [`Task`], and the window's size,
//!   scale and appearance are those of that view and its screen. [`WindowOptions`] has only the
//!   window's [`name`](WindowOptions::name): `GpuiActivity` shows the window that has none, and
//!   `GpuiView(context, "player")` the one called `"player"`. Windows of different names can be
//!   on screen at once, in one `Activity` or several, each with its own views, focus and input,
//!   and removing a `GpuiView` leaves the others as they are. A window stays open, with its state,
//!   while no `GpuiView` shows it, until [`Window::remove_window`] closes it: the app drops its
//!   root view, the `GpuiView` that showed it is left empty, and a window of that name that the
//!   app opens again is shown there from the start. A [`WindowId`] is that of the name, while a
//!   [`WindowHandle`], which [`App::windows`] and [`App::active_window`] also give, reaches only
//!   the window that one [`App::open_window`] opened. A key pressed while nothing in the
//!   `Activity` has focus goes to the window whose `GpuiView` was added last, and a scroll handle,
//!   list state, text input state or driven value is for the elements of one window. [`list`] and
//!   [`uniform_list`] are each a `RecyclerView`, and the host scrolls them, a frame at a time where
//!   [`android::ListStateExt`] or [`android::UniformListScrollHandleExt`] asks it to. A list in
//!   [`FollowMode::Tail`] is kept at its end by the host as it lays the list out, so
//!   [`ListState::is_following_tail`] is what the host last told of the list, or what the app did
//!   since, and the list has one lane. Where a list and its items are,
//!   [`ListState::bounds_for_item`], [`ListState::viewport_bounds`] and
//!   [`ListState::is_scrolled_to_end`], is likewise what the host last told, as it scrolled or
//!   laid out the list, and not as an element that the list is in was scrolled or in the middle
//!   of an animation of an item's size: telling of those would make each frame of a parent's
//!   scroll or of the animation a turn of the app. An item that the
//!   host has yet to lay out has no bounds, as one that GPUI has yet to measure has none, and
//!   [`ListState::scroll_by`] scrolls from where the host has the list once it hears of that. What
//!   a [`ScrollHandle`] says of where its element and that element's children are is also what the
//!   host last told, as it laid them out, and its [`max_offset`](ScrollHandle::max_offset) is zero
//!   on an axis that the element does not scroll along. The bounds in an overlay with an
//!   [anchor](android::Overlay::anchor) are those before the host moves the overlay there. An [`svg`]
//!   that is given no text color of its own takes the one that an element around it gives, where
//!   GPUI's shows nothing. Built for
//!   `wasm32-unknown-unknown`, as a guest that a native host runs ([`android::wasm`]),
//!   [`Application::run`] returns once the app has launched, and the tasks of the
//!   [`BackgroundExecutor`] run on the app's one thread, between its turns. [`HighlightStyle`]
//!   and [`TextRun`] also have a `brush` that fills the letters with a gradient or an image, the
//!   `shadows` that they cast ([`android::Brush`] and [`android::TextShadow`]), and a
//!   `font_size`, `baseline_shift` and `letter_spacing` of their own, which the highlights of a
//!   [`StyledText`] and of an [`android::TextInput`] draw, so a [`HighlightStyle`] is `Clone` but
//!   not `Copy`. [`TextStyle`] also has a `brush`, which [`android::StyledExt::text_brush`] gives,
//!   the `font_variations` of a variable font ([`android::FontVariations`]), a `text_direction`,
//!   `hyphens` and a `line_break` ([`android::TextDirection`], [`android::Hyphens`] and
//!   [`android::LineBreak`]), and [`TextAlign`] a `Justify` beside GPUI's sides. [`Fill`] has a
//!   `Brush` beside its `Color`, and [`Style`] a `border_brush`, a `mask_brush`, a `layer`, a
//!   `blend_mode` and a `color_filter`, which [`android::StyledExt`] gives. The host cuts a
//!   text of more than one line that has `text_ellipsis_start` or `text_ellipsis_middle` at its
//!   end, as Android does, and lays out a grid's tracks as `grid_cols` and `grid_rows` do whatever
//!   their minimum size. The rem size ([`Window::set_rem_size`]) and the system's font scale both
//!   scale a text whose size is in rems, and only the rem size scales any other length in rems.
//!   [`Window::with_rem_size`] is for what its closure itself reads and paints: the elements that it
//!   returns are laid out later, in the window's rem size. The host draws no frame of a window that
//!   nothing shows, so what [`Window::on_next_frame`] is given waits until a `GpuiView` shows it.
//!   [`Window::prompt`] shows Android's `AlertDialog` over the `Activity` that shows the window, again
//!   in the one that Android makes in its place, and Android's back and a touch outside it answer
//!   with the first [`PromptButton::Cancel`]. The view of [`App::set_prompt_builder`] is shown over
//!   everything else in the window, which takes no input meanwhile. A click is made by a tap, a
//!   mouse's left button, a key or an accessibility service, never by a mouse's other buttons,
//!   which [`android::PointerEventElement`] tells of, and a listener of
//!   [`on_mouse_down_out`](InteractiveElement::on_mouse_down_out) runs as a finger comes down,
//!   where GPUI's runs once the finger has tapped. The styles of
//!   [`focus`](InteractiveElement::focus) are drawn under the highlight that Android gives the view
//!   that a keyboard focuses, unless the element has
//!   [`focus_visible`](InteractiveElement::focus_visible) styles too. Android moves focus to
//!   another view when the one that has it goes away, such as with a list's row that is scrolled
//!   out of sight, if no listener of [`Context::on_focus_lost`] has.
//! - **Replaced:** an overlay ([`android::overlay`]) takes the place of `anchored` and `deferred`,
//!   [`android::AccessibleElement`] of the `aria_` methods, [`android::Timing::spring`] of
//!   `with_spring`, [`android::PointerEventElement`] of the scroll wheel and touch events,
//!   [`android::TextInput`] of `EntityInputHandler`, [`android::WindowExt::measure_text`] of
//!   `text_system`, and the host's services, such as [`android::Clipboard`] and
//!   [`android::PostNotification`], of GPUI's platform services.
//! - **Not ported yet:** among the most used, assets and image caches ([#889](https://github.com/namecallfilter/gpui-android/issues/889)), drag
//!   and drop ([#904](https://github.com/namecallfilter/gpui-android/issues/904)), tooltips
//!   ([#905](https://github.com/namecallfilter/gpui-android/issues/905)), and cached views and
//!   task priorities ([#907](https://github.com/namecallfilter/gpui-android/issues/907)).
//! - **Desktop only, so absent:** windows that the user moves, resizes and decorates, menus,
//!   displays, the mouse cursor's visibility and screen capture.
//!
//! What GPUI does not have, such as the bridge to the host's Kotlin, native views, overlays,
//! safe areas and test tags, is in [`android`]. Each file of `gpui-android-core` that is adapted
//! from GPUI names its upstream file in a header comment. [`prelude`] stays GPUI's own, and
//! `use gpui::android::prelude::*;` beside it brings the methods that [`android`]'s traits add into
//! scope, as `use gpui::components::prelude::*;` does those of the components.
//!
//! # Stability and the wire version
//!
//! Until version 1.0, a new minor version, such as `0.2.0`, can change the API or the wire format,
//! and any commit between two releases can. An app that `gpui-android new --gpui-path` makes treats
//! a commit as the version: its `Cargo.toml` depends on a checkout's `crates/gpui-android` by path,
//! and its Gradle settings include the same checkout's `android/` builds. An app that takes the
//! crate from crates.io takes the host, `io.github.namecallfilter.gpui:host`, and the Gradle plugin,
//! `io.github.namecallfilter.gpui`, of the same version from Maven Central, or includes the
//! `android/` builds from a checkout of the same release's tag, such as `v0.9.5`.
//!
//! The library and the host speak a binary format, the wire, which `gpui-android-wire` defines and
//! `gpui_android_wire::WIRE_VERSION` numbers, so they must come from the same release or commit:
//!
//! - The host's `GpuiView.load` refuses a library of another wire version, with an
//!   `IllegalStateException` before the app starts, and `Batch::parse` refuses a batch of another
//!   version.
//! - The version changes at a release, by one if the format, any of its codes or the natives of
//!   the host's `Bridge` changed since the previous release, and not in each pull request, so it
//!   does not tell two commits of `master` apart.
//! - A prop id, node kind or op code that is removed is never reused.
//!
//! A release therefore publishes the crates to crates.io and the host and the Gradle plugin to
//! Maven Central under one version, and its tag covers all of them.
//!
//! # Networking
//!
//! The engine has no HTTP client. An [`img`] loads a network image on the host, with Coil, and the
//! host's manifest gives every app the `INTERNET` permission. The request has the HTTP headers that
//! [`android::ImageElement::headers`] gives it, and a Kotlin interceptor that the app registers with
//! `GpuiHost.registerImageRequestInterceptor` changes any request for an image, with the options
//! of [`android::ImageElement::request_options`]. An app makes its own requests one of two
//! ways, either of which runs them off the app thread and off Android's main thread:
//!
//! - **In Kotlin**, behind an [`android::HostMethod`] that [`android::AppExt::call_host`] calls,
//!   where Android's own HTTP stack handles TLS, the trust store, proxies and the network security
//!   config, and the Rust library does not grow. An exception that the method throws reaches Rust
//!   as [`android::HostError::Failed`], or as [`android::HostError::Coded`] if it is a
//!   `HostCallException`, and a `ByteArray` that it returns, such as a response's body, reaches an
//!   [`android::HostBytes`] without JSON.
//! - **In Rust**, with `reqwest` on a Tokio runtime of the app's own, as the engine's two
//!   executors are not Tokio's. The app spawns a request on the runtime and awaits its
//!   `JoinHandle` in [`App::spawn`], and never blocks the app thread on it. TLS goes through
//!   rustls, which checks certificates against Android's trust store with
//!   `rustls-platform-verifier`. The verifier needs the JVM and a `Context` before the first
//!   handshake, so the library exports a JNI function that passes them to
//!   `rustls_platform_verifier::android::init_with_env`, which the app's `Application.onCreate`
//!   calls after `GpuiView.load`. The app also depends on the verifier's
//!   `org.rustls:rustls-platform-verifier` AAR, from rustls' Maven repository, and with R8 keeps
//!   its classes and the JNI class.
//!
//! # Plugins
//!
//! A plugin, such as `gpui-android-webview` or `gpui-android-video`, brings something of Android's
//! to apps as a crate that the app depends on beside this one and an Android library that the
//! app's Android build depends on.
//! [`plugins/README.md`](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
//! describes how to write and use one.
//!
//! # Other crates
//!
//! - `gpui-android-wire`, which [`android::wire`] re-exports, is the protocol between the engine
//!   and the Android host, with which a test reads the batches of a `TestApp`, and
//!   `gpui-android-layout` is the layout that the host runs.
//! - `gpui-android-preview` draws an app's screen as an SVG on a desktop.
//! - `gpui-android-wasm` runs an app built for `wasm32-unknown-unknown` on Android, in an
//!   interpreter, and loads each new build of it in its place while it runs. The Gradle plugin puts
//!   an app's debug builds in this WASM mode with `-Pgpui.wasm=true`.
//! - `gpui-android-cli` is `gpui-android new`, which makes an app, and `gpui-android dev`, which
//!   loads each new build of an app in WASM mode into it while it runs.

pub use gpui::*;
#[cfg(feature = "components")]
pub use gpui_android_components as components;
#[cfg(feature = "material-symbols")]
pub use gpui_android_material_symbols as material_symbols;
