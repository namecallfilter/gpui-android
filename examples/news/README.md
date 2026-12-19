# News

Halftone, an adaptive Material 3 news reader built with gpui-android: a feed of stories by topic, a reader with a
collapsing hero and a pinch-to-zoom lightbox, saved stories that outlive the app, and topics, in the system's colors and
in light and dark mode.

| What | Where |
| --- | --- |
| A navigation bar on a phone, and on a window of expanded width a rail and the list beside the story that is open | [`src/lib.rs`](src/lib.rs) |
| The feed: a search bar over a `Carousel` of the editor's picks, and a `TabPager` of topics whose pages are lists with filter chips and pull to refresh, which brings two new stories the first time | [`src/feed.rs`](src/feed.rs) |
| Story cards with pictures that show a placeholder while they load and a stand-in if they cannot, a reading-time badge and a bookmark, prefetched as the pager turns to their page | [`src/cards.rs`](src/cards.rs) |
| The reader: a hero picture with parallax that the top bar takes over as the story scrolls, a serif headline, a byline, a pull quote, more stories in the topic, and sharing with `Share::text` | [`src/reader.rs`](src/reader.rs) |
| A tap on the hero opens it full screen, where two fingers zoom, one finger pans, a double tap zooms, and a swipe down closes it | [`src/lightbox.rs`](src/lightbox.rs) |
| Saved stories, kept with `WritePreference` and read back with `ReadPreference`, and snackbars that view or undo a change | [`src/library.rs`](src/library.rs), [`src/saved.rs`](src/saved.rs) |
| The Topics screen, whose tiles open the feed at their topic's page | [`src/topics.rs`](src/topics.rs) |

Building it needs the Rust target `x86_64-linux-android` (or `aarch64-linux-android` for a phone),
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk), JDK 17 or later, and the Android SDK, which `ANDROID_HOME` or `sdk.dir` in
`local.properties` names, with an NDK of r28 or later. From the root of the checkout:

```sh
cargo test -p news                                                  # the headless tests
android/gradlew -p examples/news installDebug -Pabis=x86_64         # builds and installs it on an emulator
```

The headless tests in [`src/tests.rs`](src/tests.rs) open the app in a phone's window and a tablet's, and switch topics,
search, save and unsave stories, and open stories and go back.

The stories are Markdown in [`articles/`](articles), and their pictures, made for this example, are WebP in
`app/src/main/assets/articles`, so that the app shows the same feed offline on any device.
