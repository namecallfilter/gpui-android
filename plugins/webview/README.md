# gpui-android-webview

First-party [gpui-android](https://github.com/namecallfilter/gpui-android) plugin for embedding Android `WebView`s. Provides the `web_view` element for displaying URLs, `WebPage` for controlled pages that outlive views (such as OAuth flows with URL rules and page events), and cookie/browsing-data helpers.

## Usage

A gpui-android plugin has two halves that must use the same release version as `gpui-android` and `io.github.namecallfilter.gpui:host`.

Add the Rust crate to your app's `Cargo.toml`:

```toml
[dependencies]
gpui-android-webview = "<version>"
```

Add the matching Android library to `app/build.gradle.kts` (it registers itself automatically via Android manifest merging):

```kotlin
dependencies {
    implementation("io.github.namecallfilter.gpui:webview:<version>")
}
```

## Documentation

- [API documentation](https://docs.rs/gpui-android-webview)
- [Plugin guide](https://github.com/namecallfilter/gpui-android/blob/master/plugins/README.md)
- [gpui-android repository](https://github.com/namecallfilter/gpui-android)
