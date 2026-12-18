# gpui-android-video

First-party [gpui-android](https://github.com/namecallfilter/gpui-android) plugin for video playback backed by AndroidX Media3 `ExoPlayer` and `PlayerView`. Supports local assets and remote streams, HLS (live and recorded), video track selection, buffering controls, ID3 timed metadata, audio focus and pausing as headphones disconnect, and listing the device's decoders of a MIME type.

## Usage

A gpui-android plugin has two halves that must use the same release version as `gpui-android` and `io.github.namecallfilter.gpui:host`.

Add the Rust crate to your app's `Cargo.toml`:

```toml
[dependencies]
gpui-android-video = "<version>"
```

Add the matching Android library to `app/build.gradle.kts` (it registers itself automatically via Android manifest merging):

```kotlin
dependencies {
    implementation("io.github.namecallfilter.gpui:video:<version>")
}
```

## Documentation

- [API documentation](https://docs.rs/gpui-android-video)
- [Plugin guide](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
