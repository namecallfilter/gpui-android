# AGENTS.md

## Repo Layout

- `crates/gpui-android` — `gpui-android`, the crate apps depend on as `gpui`: re-exports the engine, with `components`, `material-symbols` and `test-support` features; its crate docs are the user guide (quick start, GPUI compatibility, stability and wire version, networking); update their compatibility section in the same PR that changes GPUI-facing behavior
- `crates/gpui-android-core` — core Rust UI engine, reconciler, and JNI bridge
- `crates/gpui-android-layout` — Taffy layout wrapper
- `crates/gpui-android-macros` — the `#[gpui::android::main]` attribute, which makes a function the app's entry point on Android
- `crates/gpui-android-wire` — Rust <-> Android wire protocol
- `crates/gpui-android-components` — Material 3 UI components, and Material Symbols behind its `material-symbols` feature
- `crates/gpui-android-material-symbols` — the Material Symbols: `generate.sh` writes `symbols.tsv`, of which `build.rs` makes a constant for each symbol
- `crates/gpui-android-preview` — draws an app's screen as an SVG on a desktop
- `crates/gpui-android-wasm` — WASM mode: the Android library that runs an app built for `wasm32-unknown-unknown` in an interpreter and loads each new build in its place; `fixtures/wasm` is its guest
- `crates/gpui-android-cli` — `gpui-android new`, which makes an app outside this repo from `crates/gpui-android-cli/template`, and `gpui-android dev`, which builds an app in WASM mode for `wasm32-unknown-unknown` on each change and pushes the build into the running debug app over `adb`
- `android/host` — Kotlin Android view host and runtime
- `android/wasm` — the Android library `io.github.namecallfilter.gpui:wasm`, the library of `gpui-android-wasm` that the Gradle plugin (`android/gradle-plugin`) adds to an app in WASM mode
- `android/fixtures` & `fixtures/*` — test apps (Cargo packages `fixture_<name>`) and their instrumented Android tests; `fixtures/blocks` builds controls that aren't Material's from the public API alone
- `examples/` — six standalone apps, indexed in `examples/README.md`
- `plugins/` — first-party plugins (`webview`, `video`); `plugins/README.md` has how to write and use one
- `benchmarks/` — the Jetpack Macrobenchmark suite against Compose: the same screens as a gpui-android app (Cargo package `bench_gpui`) and a Compose app, the benchmarks, the baseline-profile generator, `footprint.py` and `analyze.py`; `benchmarks/README.md` has how to run it
- `api/` — the public API of each published crate, which `.github/scripts/public_api.py` writes, and GPUI's in `api/gpui/` with the reason for each difference from it; `api/README.md` has where each area of the API stands
- `SPEC.md` — local design spec (gitignored)
- `.github/REVIEW.md` — code review policy (always read from `master`)

## Layers

Each layer builds on the public API of the one below it alone, as an app or an outside crate does:

- **Engine** (`gpui-android-core`, `-wire`, `-layout`, `android/host`): GPUI's API and the general building blocks of Android UI, such as elements, layout, drawing, text, input, lists and the bridge to Kotlin. No design system: no Material colors, shapes, motion, strings or components.
- **Components** (`gpui-android-components`, `gpui-android-material-symbols`): Material 3, built from the engine's blocks. **Plugins** (`plugins/`): Android libraries that the host does not bring.
- **Apps**: their own features, such as the ones of the app that asked for a block.

When an app asks for a feature, first try to build it in a crate outside this repo with the public API alone. If something stops it, add the smallest general building block that removes it, not the finished feature. Unrelated apps should be able to use the block as it is, and `fixtures/blocks` gets a use of it. A convenience on top of a block goes in the layer above it.

## Local Verification Commands

Run the checks that apply to your change once, before marking the PR ready ([How Much to Test](#how-much-to-test)):

```bash
# Rust checks (matches .github/scripts/rust-checks.sh)
bash .github/scripts/rust-checks.sh
# Equivalent individual commands:
# cargo +nightly fmt --all -- --check
# cargo clippy --workspace --all-targets --all-features -- -D warnings
# cargo clippy -p gpui-android -p gpui-android-core -p gpui-android-components -p gpui-android-video -p gpui-android-webview -- -D warnings
# cargo clippy --workspace --exclude 'fixture_*' --exclude gpui-android-cli --exclude gpui-android-preview --target aarch64-linux-android -- -D warnings -A clippy::missing_const_for_thread_local
# cargo clippy -p gpui-android -p gpui-android-core -p gpui-android-components -p hello --target wasm32-unknown-unknown -- -D warnings
# RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
# cargo test --workspace --all-features

# The public API files in api/ (CI's step after rust-checks.sh); without --check, it writes them again
python .github/scripts/public_api.py --check
# First-party code that names what the engine or host hides from its public API
python .github/scripts/public_api.py --uses

# Android host checks (matches .github/scripts/host-checks.sh)
bash .github/scripts/host-checks.sh
# Equivalent individual commands (from android/):
# ./gradlew :host:testDebugUnitTest :video:testDebugUnitTest :webview:testDebugUnitTest :gradle-plugin:test
# CARGO=true ./gradlew :host:lintDebug :fixtures:lintDebug :fixtures:compileDebugAndroidTestKotlin --continue --quiet

# Device tests (when touching android/host, JNI, or UI behavior)
# On DroidSim, without an emulator: every API 37 test but those marked @EmulatorOnly. On Windows it needs WSL.
python .github/scripts/droidsim.py [suite ...]
# On a running emulator: all of them
cd android && ./gradlew :fixtures:connectedAndroidTest -Pabis=x86_64
```

## How Much to Test

- **While you work:** run only the tests for what you changed, such as `cargo test -p <crate> --test <file>` or `python .github/scripts/droidsim.py <suite>`.
- **Once per PR, when it is ready:** run `rust-checks.sh` and `public_api.py --check`, and for a host or UI change also `host-checks.sh` and the DroidSim suites it touches. A docs-only PR needs none of them.
- **After review fixes or a clean rebase:** rerun only the tests for what changed. CI's required `rust` and `host` checks run the rest on the PR, except the device tests, which run nightly.
- **Don't** rerun a suite that passed, benchmark, compare with the old code, or break code on purpose to see a test fail, unless the issue or the maintainer asks for it.
- **Test more** only for a bug that is hard to reproduce or a risky change, and say why in the PR.

## Review Pushback & Scope Control

- **Author pushback rule:** Evaluate every review finding skeptically. Reject contrived edge cases, style nits, or out-of-scope requests with a 1-line `Left as is: <reason>` note instead of blindly editing code.
- **Diff-bloat circuit breaker:** If addressing review comments would grow the PR diff by **>30%** or add **>200 LOC** of non-spec defensive code/tests, stop and reject the finding or escalate to the user.
- **Mutation testing scope:** Run mutation testing only when the issue or the maintainer asks for it, and keep it strictly scoped to core engine invariants (reconciler, layout, wire protocol, Android lifecycle). Do not run exhaustive mutant-kill passes on Material UI component wrappers (`crates/gpui-android-components`).

## Branching, Stacking & Merging

- Default to small (~100–400 LOC), independent PRs off `master` in parallel worktrees.
- Never use branch prefixes (e.g., use `fix-focus-leak`, not `fix/focus-leak`). Use conventional commits and never add AI attribution (`Generated with ...`, `Co-Authored-By`, etc.).
- Give every PR a conventional title, and fill out every section of `.github/pull_request_template.md` in its body with one Risk Tier box checked. `gh pr create --body` does not apply the template and no CI check catches a missing section, so check the PR yourself after you open it.
- Only stack PRs (max 2–3 deep) when PR #2 strictly depends on PR #1. Base PR #2 on PR #1's branch and add `Stacked on #<pr>` to its body. Enable its auto-merge only after PR #1 has merged and GitHub has retargeted it to `master`: no check is required on another base branch, so auto-merge would merge it into PR #1's branch at once.
- Merging uses GitHub native Auto-Merge: once review has converged, click **Enable auto-merge** or run `gh pr merge <pr> --auto --merge`, and GitHub merges the PR when the `master` ruleset's required checks, `rust` and `host`, pass. `gh pr merge <pr> --disable-auto` cancels it.

## CI Emulator Discipline

- Rely on local emulator runs and the nightly API 29 / API 37 scheduled CI run instead of manually dispatching 30-minute Android CI runs (`gh workflow run ci.yml -f android=true`) on routine PRs.

## Releasing

- Before a minor release, check the API's breadth: read `git diff v<previous minor>.. -- api/` for finished features where a building block belonged, and bring `api/README.md`'s table up to date with the open issues.
- Bump the version in `Cargo.toml` (`[workspace.package]` and the workspace's own crates in `[workspace.dependencies]`) and in `android/publishing.gradle.kts`.
- Rehearse it with `gh workflow run release.yml -f tag=vX.Y.Z`, a dry run by default.
- Push the tag `vX.Y.Z` only when the user says to release. `.github/workflows/release.yml` then publishes the crates, the Maven artifacts if their secrets are set, and the GitHub Release; its header lists the secrets. Rerun it after a failure: it skips what is already published.

## Orchestration: Threads vs Sub-agents

This section is the user's standing request for separate threads. It overrides any tool default that prefers sub-agents.

- **Orchestrator:** only dispatches and tracks work. Launch every implementation task, however small, as a top-level worktree thread (`t3_thread_launch` with a `workspaceStrategy`) in the `gpui-native development` thread group. Never use `delegate_task` for work that edits the repo.
- **Sub-agents (`delegate_task`):** only for PR reviews — fresh-context, read-only (`isolation: "shared"`) on **Claude Opus 5.6 (`effort: "high"`, or `"xhigh"` for High-risk PRs)** reading `.github/REVIEW.md` from `master` — and small read-only lookups.
- **Workers:** implement your own issues in your own worktree. Don't launch threads or delegate implementation; delegate only reviews and lookups.
- **Handoff:** every worker brief includes the orchestrator's thread ID. The worker stays silent while working, then sends one DONE or BLOCKED message with `t3_thread_send`.

## Thread & Emulator Hygiene

- Retire worker threads every 1 milestone or ~5–8 PRs to avoid context rot.
- Store durable state in GitHub issues and `SPEC.md` — not in thread history.
- Coordinate shared local emulators with a disk lockfile rather than inter-agent chat pings.

## Issues & Upstream GPUI Sync

- **Filing issues:** Always use `bash .github/scripts/new-issue.sh` (never raw `gh issue create`), as only the script checks an issue. Every issue must have a conventional title, a `type:*` label, at least one `area:*` label (except `type:docs`), a milestone or `--backlog`, and `## Problem`/`## Scope` + `## Acceptance Criteria`. A feature outside tooling and CI also needs `## What stops an app` (what stopped an attempt to build it in a crate outside this repo: a few lines of its code or a link), `## Building block` (the smallest general one), `## Prior art` (how Compose or another framework does it) and `## Other apps` (at least two unrelated kinds of app that would use it as it is).
- **Tracking status:** Use GitHub Projects v2 workflows (linking PRs with `Closes #<n>`) rather than status labels.
- **Syncing upstream GPUI:** Sync per upstream release (not per commit) using `bash scripts/upstream-diff.sh [from_ref] [to_ref]`, updating the adapted files' upstream header comments and the `gpui-android` crate docs' compatibility section alongside any ported APIs.
