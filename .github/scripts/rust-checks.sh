#!/usr/bin/env bash
set -euxo pipefail

# The tests' build takes twice as long with debug info, which adds only line numbers to a backtrace.
export CARGO_PROFILE_DEV_DEBUG=0

cargo +nightly fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
# Cargo gives a crate the features that any package of the command asks for. `--workspace` has apps that ask for
# the components and `gpui-android-preview`, which asks for `test-support`, so it never checks the default features.
cargo clippy -p gpui-android -p gpui-android-core -p gpui-android-components -p gpui-android-video -p gpui-android-webview -- -D warnings
# What apps build for Android. The fixtures have no code for Android alone, so the first command checks all of theirs.
# Clippy does not see that a `const` thread local is one on a target without native thread locals.
cargo clippy --workspace --exclude 'fixture_*' --exclude gpui-android-cli --exclude gpui-android-preview --target aarch64-linux-android -- -D warnings -A clippy::missing_const_for_thread_local
# What an app builds for `wasm32-unknown-unknown`, to run as the guest of a native host. The guest's own code is built for
# that target alone.
rustup target add wasm32-unknown-unknown
cargo clippy -p gpui-android -p gpui-android-core -p gpui-android-components -p hello --target wasm32-unknown-unknown -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
cargo test --workspace --all-features
