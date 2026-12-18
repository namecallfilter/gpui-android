# Tracker

A Material 3 Expressive tracker of sleep, steps and spending built with gpui-android: a dashboard of custom charts, a
multi-step entry form and a profile with passkeys, in the system's colors and in light and dark mode.

| What | Where |
| --- | --- |
| A dashboard whose chips pick the day, the week or the month, with rings that sweep in to show the daily goals and a card for each metric that picks the one the charts show | [`src/dashboard.rs`](src/dashboard.rs) |
| A smooth trend chart drawn on a `canvas`, with a gradient fill, axis labels, and a callout that a drag scrubs from point to point with a haptic tick at each, and a segmented bar of the metric's categories | [`src/charts.rs`](src/charts.rs) |
| A four-step entry form that checks each step, with the date and the time typed into masked fields or picked with `DatePicker` and `TimePicker` in a sheet, chips, a slider for the hours slept, and haptic feedback on a blocked step and on saving | [`src/entry_form.rs`](src/entry_form.rs) |
| A profile whose name and email fields tell autofill services what they hold, a passkey made and signed in with through Credential Manager, and sliders for the daily goals | [`src/profile.rs`](src/profile.rs) |
| The tab, the date range, the account, the goals, the logged entries and the entry being written, kept with `SaveState` and put back with `RestoredState` after Android kills the process | [`src/lib.rs`](src/lib.rs) |

Building it needs the Rust target `x86_64-linux-android` (or `aarch64-linux-android` for a phone),
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p tracker                                               # the headless tests
android/gradlew -p examples/tracker installDebug -Pabis=x86_64      # builds and installs it on an emulator
```

The sample entries are made up, and the same each time for each day. The passkey requests are for `example.com`, which
doesn't list this app in its Digital Asset Links, so Credential Manager turns them down and the profile says why. A
real app gets each request from its server.

To see the state come back, open the app, change a tab or start an entry, put it in the background, and run
`adb shell am kill io.github.namecallfilter.gpui.example.tracker` before opening it again.
