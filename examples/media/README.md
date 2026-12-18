# media

A podcast and video player in Material 3 Expressive. It browses a catalog of shows and episodes, keeps a queue, and
plays from a mini-player docked above the navigation bar that a tap or a drag opens into the now-playing sheet over a
blurred backdrop of the show's artwork, with skip back and forward, a scrubber and a choice of speed. A video series
plays in the sheet, full screen, or in picture-in-picture, which the app also enters as the user leaves it while a
video plays. A video pauses once no one sees it, as when the user closes its picture-in-picture window, while a podcast
plays on. The app tells Android's media session what plays, so the buttons of the picture-in-picture window, of a
headset and of other devices that control media play, pause, seek and move through the queue.

It is laid out as `gpui-android new` makes an app: `src/lib.rs` is its Rust library, `tests/` its headless tests, and
`app/` the Android app that shows it, which builds the engine, the host and the video plugin from this checkout. Its
icons beyond Material Symbols' own are in `assets/icons`.

Everything it plays and shows is bundled, so it works offline: the shows' covers are in `app/src/main/assets/covers`,
and every episode plays the one minute clip `app/src/main/assets/media/sample.mp4`, while the lists show each episode's
own length. The covers, the clip and its music were made for this example. `MediaApp` gives the plugin's players
software decoders first, as the hardware ones of the Android 17 emulator fail.

Building it needs the Rust targets `aarch64-linux-android` and `x86_64-linux-android`,
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p media                                                  # runs the headless tests
android/gradlew -p examples/media installDebug                       # builds the app and installs it on the connected device
android/gradlew -p examples/media installDebug -Pabis=x86_64         # builds the library for an emulator alone
```

The app's id is `io.github.namecallfilter.gpui.example.media`.
