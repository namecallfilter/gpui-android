# Plugins

A plugin brings something of Android's to gpui-android apps, such as a web view, a video player, a map or a camera, as
two halves that ship together. An app takes them as two dependencies, with no code of its own to wire them up:

- **A Rust crate**, which the app's crate depends on. It gives the app elements, and the methods and streams of its
  Android half. Cargo links it into the app's one library, so it is a plain library crate and never a `cdylib`.
- **An Android library**, which the app's Android build depends on. It makes the views of those elements and answers
  the methods and streams.

`webview` and `video` here are first-party plugins built this way, and their directories are laid out as this file
describes.

## The Rust crate

An element of the plugin is a `gpui::android::native_view` of one of the plugin's names, given its arguments with
`NativeView::arguments`:

```rust
#[derive(Serialize)]
struct Arguments<'a> {
	url: &'a str,
}

pub fn web_view(url: &str) -> NativeView {
	native_view("io.github.namecallfilter.gpui.webview").arguments(&Arguments { url })
}
```

The arguments are any `Serialize` value that is a JSON object, as a struct with named fields is. The host gives them to
the view when it makes it and again each time they change, so a render that gives the same arguments costs nothing on
the main thread.

What the plugin's Android code does on its own, such as playing a video, the crate reaches with `HostMethod`s and
`HostStream`s, called with `AppExt::call_host` and opened with `AppExt::open_host_stream`.

## The Android library

The library depends on the host, and has a class that implements `GpuiPlugin`. Its `register` registers the plugin's
native views with `GpuiView.registerNativeView`, and its methods and streams with `GpuiHost.registerMethod` and
`GpuiHost.registerStream`:

```kotlin
class WebViewPlugin : GpuiPlugin {
	override fun register(context: Context) = GpuiView.registerNativeView("io.github.namecallfilter.gpui.webview", Pages)

	private object Pages : NativeViewFactory<WebView> {
		override fun create(context: Context) = WebView(context)

		override fun update(view: WebView, arguments: JSONObject) = view.loadUrl(arguments.getString("url"))
	}
}
```

The library's manifest names the class in a meta-data entry of its `application`, whose value is `GpuiPlugin`'s name:

```xml
<application>
	<meta-data
		android:name="io.github.namecallfilter.gpui.webview.WebViewPlugin"
		android:value="io.github.namecallfilter.gpui.GpuiPlugin" />
</application>
```

Android's manifest merger puts the entry in the app's manifest. `GpuiView.load`, which `GpuiActivity` and
`GpuiHost.callApp` call before the app starts, makes each plugin that the manifest names with its constructor that takes
no arguments, and calls its `register` once a process, on the main thread. The host's consumer rules keep the classes
that implement `GpuiPlugin` from R8. A plugin that takes dependencies, such as those that Hilt or Koin inject, is made by
the app, which gives it to `GpuiHost.registerPlugin` in `Application.onCreate`; `GpuiView.load` then registers it in
place of making one of its class.

The host makes a native view's view again for each new Activity, and for a row of a list that comes back after the list
let go of it, so what has to outlive a view, such as a player or a map's camera, the library keeps outside of it. An
element's arguments name it, for example by an id that the Rust crate gives each of its elements. `plugins/video` keeps
each player for as long as the app keeps a stream that opened it, and its views show the player whose id their
arguments give while they are in a window.

A plugin whose Android half an app sets up, such as the players' decoders, has a setting of its own that the app sets
before the plugin uses it, such as in `Application.onCreate`, as `fixtures/video` sets `VideoPlugin.playerBuilder`.

## Names

The names that the two halves share, of native views, methods and streams, start with a prefix of the plugin's own, such
as its Android package, so that two plugins never register the same one. Names that start with `gpui.` are the host's.
The Rust crate keeps each name in a constant, which its Android library repeats.

## A plugin's directory

```
plugins/webview/
  Cargo.toml                  # the crate, gpui-android-webview
  src/lib.rs
  tests/                      # headless tests of what the crate sends the host
  android/                    # the Android library
    build.gradle.kts
    src/main/AndroidManifest.xml
    src/main/kotlin/...
```

A first-party plugin's library is a project of `android/settings.gradle.kts` that depends on `project(":host")`. A
plugin of the app's own can be a library project of the app's build, which depends on
`io.github.namecallfilter.gpui:host` as the app does.

## Using a plugin

The app's crate depends on the Rust half:

```toml
[dependencies]
gpui-android-webview = { path = "../gpui-android/plugins/webview" }
```

and its Android build on the Android half, from the checkout that it builds the host from:

```kotlin
// settings.gradle.kts
includeBuild("../gpui-android/android") {
	dependencySubstitution {
		substitute(module("io.github.namecallfilter.gpui:host")).using(project(":host"))
		substitute(module("io.github.namecallfilter.gpui:webview")).using(project(":webview"))
	}
}

// app/build.gradle.kts
dependencies {
	implementation("io.github.namecallfilter.gpui:host")
	implementation("io.github.namecallfilter.gpui:webview")
}
```

The `io.github.namecallfilter.gpui` Gradle plugin builds the app's crate, which has the plugin's Rust half in it, and
Gradle packages the Android half as it packages any library, so the Gradle plugin needs nothing of its own for a
plugin. `fixtures/webview` is an app that uses `plugins/webview`, and `fixtures/video` one that uses `plugins/video`.
