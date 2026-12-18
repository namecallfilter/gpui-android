# Chat

A Material 3 messaging app built with gpui-android: an inbox of conversations, a thread for each, and a composer, in
the system's colors and in light and dark mode.

| What | Where |
| --- | --- |
| An inbox that a search narrows down, with avatars, unread badges and a "Start chat" button that opens a sheet of people | [`src/inbox.rs`](src/inbox.rs) |
| A thread in a virtualized `list` that starts at the latest message, with sticky day headers, bubbles grouped by author, a photo, an animated GIF, and a pill that jumps back to the latest | [`src/thread.rs`](src/thread.rs) |
| A composer that grows to five lines, highlights `@mentions` as they are typed and suggests the people they may be, attaches photos from the photo picker, and sends with haptic feedback | [`src/composer.rs`](src/composer.rs) |
| A sheet, opened with a long press on a message, of emoji reactions, "Copy text" and "Share" | [`src/thread.rs`](src/thread.rs) |
| The bell in the inbox, which has someone message the user two seconds later with a notification that opens their conversation | [`src/notification.rs`](src/notification.rs) |
| Predictive back from a thread to the inbox, and the keyboard pushing the composer up as it slides in | `Navigator` and `Scaffold` of `gpui::components` |

Building it needs the Rust target `x86_64-linux-android` (or `aarch64-linux-android` for a phone),
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p chat                                                  # the headless tests
android/gradlew -p examples/chat installDebug -Pabis=x86_64         # builds and installs it on an emulator
adb shell am start -d gpui-chat://conversation/2                    # opens Maya's conversation
```

`gpui-chat://conversation/<id>` links, which the notifications carry, open conversation `<id>` over the inbox. The app's
`GpuiActivity` is `singleTask`, so a link reaches the Activity that is open rather than starting another.

The photo and the animated heart are the app's assets, in `app/src/main/assets`, made for this example.
