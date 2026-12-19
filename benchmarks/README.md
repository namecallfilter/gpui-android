# Benchmarks

gpui-android against Jetpack Compose, measured with [Jetpack Macrobenchmark](https://developer.android.com/topic/performance/benchmarking/macrobenchmark-overview)
on two apps that draw the same screens the same way.

| | |
| --- | --- |
| `gpui/` | The screens in gpui-android (Cargo package `bench_gpui`), and in `gpui/app` its app, `io.github.namecallfilter.gpui.bench.gpui` |
| `compose/` | The same screens in Jetpack Compose, `io.github.namecallfilter.gpui.bench.compose` |
| `content/` | What both apps show: the stories, the chat's messages, the artwork, and the window theme |
| `macrobenchmark/` | The benchmarks, and `BaselineProfileGenerator`, which records each app's baseline profile |
| `footprint.py` | Each APK's size, dex and native libraries, and each app's memory and views after scrolling |
| `analyze.py` | A run's metrics as Markdown, with the frames and trace sections of its Perfetto traces |

Each app opens the screen its link names: the launcher's intent opens the greeting, `bench://news` a news feed of 60
stories with tabs, chips, artwork, avatars, badges and bookmarks, and `bench://chat` a chat with a composer and a bottom
sheet of attachments.

## Workloads

1. **Startup** (`StartupBenchmark`): the greeting and the feed, cold and warm, in both apps. `timeToInitialDisplayMs` is
   to the first frame, which in gpui-android waits for the app's first batch of views. `timeToFullDisplayMs` is to the
   frame after the app reports itself fully drawn, as each does through the Activity's `FullyDrawnReporter`: the greeting
   at once, and the feed once its stories, which it loads off the main thread, show.
2. **Feed scroll** (`ScrollBenchmark`): the feed flung down four times and back up four times, 1.5 s apart.
3. **Mutation and gestures** (`ChatBenchmark`): `typeAndSend` types three messages with `input text` and sends each, which
   the list adds and scrolls to; `dragSheet` drags the sheet of attachments 300 dp down and back up three times, and
   it springs back open each time.
4. **Footprint** (`footprint.py`): the release APKs for one ABI, their dex and native libraries, and, after the feed is
   flung, the process's PSS, the graphics buffers in it, its RSS and peak RSS, and the views in its window.

Workloads 2 and 3 report:

| Metric | |
| --- | --- |
| `frameDurationCpuMs` P50, P90, P95, P99 | CPU time of each frame, on the main thread and RenderThread |
| `frameOverrunMs` P50, P90, P95, P99 | How late each frame was for its deadline; negative is early |
| `frameCount` | Frames drawn |
| `jankPercent` | Frames that the frame timeline saw presented late |
| `doFrameAverageMs` | `Choreographer#doFrame` on the main thread, on average |
| `gpui:renderSumMs`, `gpui:applySumMs` | gpui-android: rendering batches on the app thread, and applying them on the main thread, in all |
| `Recomposer:recomposeSumMs` | Compose: recomposing what changed, in all; a lazy list composes its new items as it measures, which this leaves out |
| `inputToDrawMs` (`typeAndSend`) | From each input to the end of the first frame drawn after the app's views took what it changed. An input that the next one follows before then is left out, so of a burst of keys, mostly its last |

## Fairness

- **The same screens.** Layouts, sizes and spacing match to the pixel, with Material 3 Expressive in Material's baseline
  colors: gpui-android derives dynamic colors as Compose does on Android 12 and 13, so the system's colors would differ
  from Android 14 on. The icons are drawn from the same Material Symbols paths. The stories, messages and artwork are the
  same files, and both apps load the artwork with Coil 3.6.3 into memory only.
- **The same build.** Both are release builds made by one block of `build.gradle.kts`: R8 with
  `proguard-android-optimize.txt`, resource shrinking, the same `minSdk` and `targetSdk`, `profileable` from the shell,
  and, with `-Pabis`, only that ABI's native libraries.
- **Baseline profiles.** `BaselineProfileGenerator` records each app's profile over every journey that the benchmarks
  measure, into its `src/main/baseline-prof.txt`, and both ship ProfileInstaller. The benchmarks compile with
  `CompilationMode.Partial(BaselineProfileMode.Require)`, as Play installs an app: the profile ahead of time, the rest
  left to the JIT. A benchmark fails if an APK has no profile. `CompilationMode.Full()` (`Compilation` in `Metrics.kt`)
  compiles everything ahead of time, which no installed app does, and hides what the profile covers.
- **The same start.** gpui-android keeps its app's state while the process lives, across Activities, so the frame
  benchmarks start each iteration in a new process.
- **The same gestures.** Swipes have fixed steps and a fixed cadence, rather than waiting for the screen to settle, which
  each app tells UiAutomator about differently.
- **Clocks.** Macrobenchmark does not lock the CPU and GPU clocks. Locking them needs a rooted device; see
  [clock stability](https://developer.android.com/topic/performance/benchmarking/microbenchmark-overview#clock-stability).
  On a retail phone, run on a cool device that is charging, compare medians, and look at the spread.

## Running

From the repository root, with the Android SDK, the NDK and `cargo-ndk` installed as for any gpui-android app, on a
device with Android 10 (API 29) or later that is unlocked, charging and on Do Not Disturb. With more than one connected,
name it in `ANDROID_SERIAL`. A run installs both apps and leaves `:gpui` installed; leave the device alone until it ends.

On a phone, such as a Pixel 11 Pro:

```sh
android/gradlew -p benchmarks :macrobenchmark:connectedBenchmarkAndroidTest -Pabis=arm64-v8a
uv run --no-project --with perfetto python benchmarks/analyze.py \
    benchmarks/macrobenchmark/build/outputs/connected_android_test_additional_output/benchmark/connected/<device>
uv run --no-project python benchmarks/footprint.py
```

On an emulator, build for `x86_64` and let Macrobenchmark run on it, which it otherwise refuses:

```sh
android/gradlew -p benchmarks :macrobenchmark:connectedBenchmarkAndroidTest -Pabis=x86_64 \
    -Pandroid.testInstrumentationRunnerArguments.androidx.benchmark.suppressErrors=EMULATOR
uv run --no-project python benchmarks/footprint.py --abi x86_64
```

An emulator shows that every benchmark runs and reports. Its numbers say little about a phone's: it renders on the
host's GPU, and its frames are not paced as a phone's are.

To run one benchmark class, add
`-Pandroid.testInstrumentationRunnerArguments.class=io.github.namecallfilter.gpui.bench.macrobenchmark.ScrollBenchmark`.
`footprint.py --sizes-only` builds and measures the APKs without a device.

### Baseline profiles

Record them again after changing a screen or a journey, on a device with Android 13 (API 33) or later, or a rooted one:

```sh
android/gradlew -p benchmarks :macrobenchmark:connectedNonMinifiedAndroidTest :macrobenchmark:copyBaselineProfiles \
    -Pabis=arm64-v8a
```

`connectedNonMinifiedAndroidTest` runs only `BaselineProfileGenerator`, against the `nonMinified` builds, whose code
keeps its names. `copyBaselineProfiles` copies what it recorded into each app's `src/main/baseline-prof.txt`, which R8
rewrites for the minified build.

## Pixel 11 Pro results

From December 19, 2026, on a retail Pixel 11 Pro (`grizzly`, Android 17 / API 37, build `CP4A.261205.008.B2`,
`arm64-v8a`, 120 Hz LTPO/ARR display) at commit `b1eca8e1`, charging over USB, on Do Not Disturb, with freshly
recorded baseline profiles for both apps. Medians of 10 iterations, except warm Feed in both apps and cold Greeting in
Compose, which recorded 9.

| Startup, ms | gpui-android TTID | gpui-android TTFD | Compose TTID | Compose TTFD |
| --- | --- | --- | --- | --- |
| Greeting, cold | 178.6 | 178.6 | 176.1 | 176.1 |
| Greeting, warm | 43.5 | 43.5 | 43.4 | 43.4 |
| Feed, cold | 204.7 | 207.6 | 180.4 | 226.8 |
| Feed, warm | 46.5 | 46.5 | 47.1 | 53.6 |

| Frames | gpui-android | Compose |
| --- | --- | --- |
| `flingFeed` `frameDurationCpuMs` P50 / P90 / P99 | 4.0 / 5.8 / 9.4 | 4.3 / 5.6 / 7.4 |
| `flingFeed` `frameOverrunMs` P50 / P90 / P99 | -11.0 / -9.4 / -6.0 | -10.8 / -9.5 / -7.7 |
| `flingFeed` `doFrameAverageMs`, `Record View#draw()` mean | 1.3, 0.16 | 1.3, 0.26 |
| `flingFeed` `frameCount`, `jankPercent` | 1004.5, 0.0 | 1025.5, 0.0 |
| `flingFeed` engine work (`gpui:render` / `gpui:apply` vs `Recomposer:recompose`) | 36.2 / 76.3 ms | 9.3 ms |
| `typeAndSend` `frameDurationCpuMs` P50 / P90 / P99 | 3.2 / 4.4 / 6.3 | 3.1 / 4.3 / 5.9 |
| `typeAndSend` `frameOverrunMs` P50 / P90 / P99 | -12.7 / -11.3 / -8.9 | -12.5 / -11.2 / -6.4 |
| `typeAndSend` `doFrameAverageMs` | 1.3 | 1.1 |
| `typeAndSend` `frameCount`, `jankPercent` | 184.0, 0.0 | 101.0, 0.0 |
| `typeAndSend` `inputToDrawMs` P50 / P90 / P99 | 11.7 / 17.9 / 40.8 | 4.8 / 9.1 / 14.6 |
| `typeAndSend` engine work (`gpui:render` / `gpui:apply` vs `Recomposer:recompose`) | 40.5 / 6.0 ms | 23.4 ms |
| `dragSheet` `frameDurationCpuMs` P50 / P90 / P99 | 4.1 / 5.8 / 7.3 | 3.6 / 5.3 / 6.9 |
| `dragSheet` `frameOverrunMs` P50 / P90 / P99 | -11.4 / -9.7 / -8.2 | -11.8 / -10.0 / -8.4 |
| `dragSheet` `doFrameAverageMs` | 0.7 | 1.5 |
| `dragSheet` `frameCount`, `jankPercent` | 227.0, 0.0 | 292.5, 0.0 |
| `dragSheet` engine work (`gpui:render` / `gpui:apply` vs `Recomposer:recompose`) | 4.5 / 0.0 ms | 36.3 ms |

| `footprint.py` (`arm64-v8a`) | APK MB | Dex MB | Native MB | PSS MB | Graphics in PSS MB | RSS MB | Peak RSS MB | Views |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| gpui-android | 4.44 | 1.33 | 2.46 | 163.2 | 121.6 | 148.3 | 155.7 | 35 |
| Compose | 2.68 | 2.23 | 0.01 | 157.4 | 122.6 | 143.6 | 152.7 | 8 |

In the Perfetto traces across all 10 iterations, `flingFeed` missed the app deadline on 2 of 9,964 frames in
gpui-android and 3 of 10,240 in Compose (`Choreographer#doFrame` max 15.80 ms vs 28.30 ms; `DrawFrame` max 15.68 ms vs
34.23 ms). `dragSheet` runs on the Android main thread via `DrivenValue` with zero `gpui:apply` batches (0.0 ms) and
zero layouts across all 3,782 `doFrame`s, versus 218 median Compose recompositions (36.3 ms). In `typeAndSend`, both
apps recorded zero late frames; gpui-android's higher `inputToDrawMs` reflects the cross-thread hop to `gpui-app` and
back (37 inputs applied in 0 frames, 22 in 1 frame, 1 in 2 frames).
