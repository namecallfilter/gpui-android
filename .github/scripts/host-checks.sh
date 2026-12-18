#!/usr/bin/env bash
set -euxo pipefail
cd android

# The Gradle plugin's tests build apps with a stand-in for Cargo that they compile with `rustc`.
./gradlew :host:testDebugUnitTest :video:testDebugUnitTest :webview:testDebugUnitTest :gradle-plugin:test
# Kotlin compiles a call to a method that is newer than the minimum Android version, and the call
# throws on an older phone. Lint checks the host's calls and the device tests' against it. The
# device tests are otherwise compiled only by a run on an emulator, which no pull request starts.
# Without the 1600 lines that name each task, the end of the output is what failed.
# On a pull request, CI names the fixtures to lint. The tests of every fixture are compiled, as a change to the host can
# break any of them. Lint packages the `:wasm` library that the wasm fixture depends on as an AAR, with a Rust library
# that it does not read and CI has no cargo-ndk to build, so its Cargo is `true`, which builds nothing.
CARGO=true ./gradlew :host:lintDebug ${FIXTURE_LINT:-:fixtures:lintDebug} :fixtures:compileDebugAndroidTestKotlin --continue --quiet
