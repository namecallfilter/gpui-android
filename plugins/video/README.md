# gpui-android-video

First-party [gpui-android](https://github.com/namecallfilter/gpui-android) plugin for video playback backed by AndroidX Media3 `ExoPlayer` and `PlayerView`. Supports local assets and remote streams, HLS (live and recorded), selection of video, audio and subtitle tracks, subtitle cues for drawing them in GPUI, buffering controls, ID3 timed metadata, audio focus and pausing as headphones disconnect, signed and extensionless stream URLs, `SurfaceView` or `TextureView` player views, listing the device's decoders of a MIME type, and Kotlin hooks that customize each `ExoPlayer`, `PlayerView`, media item and media session.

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

## Background playback

A player opened with `Media::background` — or an app-managed `BackgroundSession` — plays on after the user leaves the app. It runs in the plugin's `AudioPlaybackService`, a foreground service with Media3's media notification (title, artist, and optional artwork URI or image bytes). `BackgroundSession` also supports live metadata/artwork updates, intercepting notification/lock-screen/headset playback commands in Rust, and handing off between `Player`s without restarting the service or creating duplicate `MediaSession`s. The plugin's manifest leaves the service out, because Google Play asks every app that declares a media foreground service to justify it. An app that uses background playback declares the service itself in `app/src/main/AndroidManifest.xml`:

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />
    <application>
        <service
            android:name="io.github.namecallfilter.gpui.video.AudioPlaybackService"
            android:exported="false"
            android:foregroundServiceType="mediaPlayback">
            <intent-filter>
                <action android:name="androidx.media3.session.MediaSessionService" />
            </intent-filter>
        </service>
    </application>
</manifest>
```

The service runs in the foreground while a background player plays. It stops when the last background player closes. If the service is not declared, opening a background player fails its playback stream.

## Documentation

- [API documentation](https://docs.rs/gpui-android-video)
- [Plugin guide](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
