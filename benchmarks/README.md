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

## Emulator smoke results

From December 11, 2026, on a `Pixel_9_Fast_2` emulator (Android 17, `x86_64`) on a Windows laptop that was building
and running a second emulator at the same time. They show that every benchmark runs and reports for both apps, not how
the apps compare: frames far past their deadline are the emulator's, and its timings vary from run to run by more than
the apps differ. Medians of 10 iterations, except Compose's warm greeting, which recorded 9.

| Startup, ms | gpui-android TTID | gpui-android TTFD | Compose TTID | Compose TTFD |
| --- | --- | --- | --- | --- |
| Greeting, cold | 5433 | 5832 | 5030 | 5030 |
| Greeting, warm | 2741 | 2741 | 2666 | 2666 |
| Feed, cold | 5746 | 7124 | 4979 | 6845 |
| Feed, warm | 3421 | 3422 | 3472 | 5017 |

| Frames | gpui-android | Compose |
| --- | --- | --- |
| `flingFeed` `frameDurationCpuMs` P50 / P90 / P99 | 126.7 / 244.7 / 445.0 | 111.7 / 194.0 / 353.3 |
| `flingFeed` `frameCount`, `jankPercent` | 88.5, 100.0 | 90.5, 99.5 |
| `typeAndSend` `frameDurationCpuMs` P50 / P90 / P99 | 169.6 / 360.2 / 623.5 | 170.4 / 388.0 / 733.2 |
| `typeAndSend` `inputToDrawMs` P50 / P90 / P99 | 787.9 / 1135.3 / 1204.0 | 210.0 / 413.1 / 705.4 |
| `dragSheet` `frameDurationCpuMs` P50 / P90 / P99 | 112.4 / 213.5 / 406.8 | 149.3 / 249.4 / 505.1 |
| `dragSheet` `frameCount`, `jankPercent` | 134.0, 100.0 | 235.0, 99.0 |

| `footprint.py --abi x86_64` | APK MB | Dex MB | Native MB | PSS MB | RSS MB | Peak RSS MB | Views |
| --- | --- | --- | --- | --- | --- | --- | --- |
| gpui-android | 7.04 | 1.11 | 5.29 | 55.3 | 189.6 | 198.3 | 118 |
| Compose | 2.68 | 2.23 | 0.01 | 42.5 | 172.3 | 182.9 | 8 |

The emulator reports no graphics memory, since it renders on the host's GPU. A phone's numbers, such as a Pixel 11
Pro's, should replace these.
