# Code Review Policy

Always read this file from `master`, never from the PR branch. Feature PRs must not weaken this policy.

## Default Verdict

Return `LGTM` with zero comments unless you find a high-confidence bug, or a pull request that adds public API or wire props has an [API shape](#api-shape) finding.

## Bar for Reporting a Finding

Report an issue **only** when all three hold:

1. **Introduced by this diff** — do not flag pre-existing code.
2. **High-confidence and reachable in real usage** — no contrived inputs, impossible states, or speculative "what if" scenarios.
3. **Concrete failure scenario** — state the exact trigger, observable broken behavior, and `file:line`.

Flag a bug class **once** (mentioning other sites briefly if needed), not on every line it occurs.

## API Shape

A pull request that adds public API (an added line in `api/`, or public Kotlin API in the host) or wire props is also checked against the layers in `AGENTS.md`. Report each of these as a finding that blocks it:

- **Too specific:** the API fits the case of the app that asked, where a smaller, general building block would cover that case and others. `TextPaint` painted only parts of a text (#716) until `Brush` replaced it (#903), and `InlineImage::overlay` stacks only images that touch (#715).
- **A design system in the engine:** `crates/gpui-android-core`, `-wire`, `-layout` or `android/host` gains Material's (or any design system's) colors, shapes, motion, strings or components. They belong in `gpui-android-components`, built on a general block in the engine, unlike Material's pull-to-refresh indicator and lifted rows in the host (#879).
- **A block that nothing builds with:** a new building block that `fixtures/blocks` does not use.

Such a finding needs no failure scenario. In its place, a finding of the first two kinds names the building block that would replace the API and an unrelated kind of app that the block serves and the API does not, and one of the third kind names the block. Without that it is speculative, and dropped.

## Explicitly Drop

- Style, formatting, naming, or cleanup nits (rustfmt, clippy, and Android lint own these).
- Speculative extensibility, abstractions, or configuration not requested by the PR, other than an [API shape](#api-shape) finding.
- Defensive checks or tests for impossible or out-of-spec states.
- Refactoring suggestions unrelated to the PR's change.
- Requests for more runs of a suite that passed. Do not rerun the checks yourself either: the author and CI run them ("How Much to Test" in `AGENTS.md`).

## Priority Bug Classes for `gpui-android`

Focus review effort on bugs that CI and unit tests easily miss:

- **JNI & Android lifecycle leaks:** leaked local/global JNI refs, Activity/Context/View leaks across configuration change or recreation, stale callbacks/handles invoked after detach or destroy.
- **API 29 compatibility quirks:** calling API 30+ platform APIs without guards, or Android 10 behavioral differences (insets, focus, ripple, shadows, fonts, `RecyclerView`/scroll behavior).
- **Rust <-> Android wire-protocol mismatches:** mismatched opcodes/tags, field ordering, units (`px` vs `dp`, signed vs unsigned), or node/ID lifecycle ordering between `crates/gpui-android-wire`, `crates/gpui-android-core`, and `android/host`.
- **Main-thread blocking:** synchronous Rust calls, contended locks, or heavy I/O/layout work on the Android UI thread.
- **Thread-safety & concurrency races:** races between the Rust app thread and Android UI thread, lock-ordering deadlocks, or stale events/frames arriving across unmount or Activity recreation.

## Risk Tiers & Convergence

- **Low risk** (docs, test-only PRs, routine Material UI component wrappers in `crates/gpui-android-components`): **0 or 1** quick review pass. CI and local tests are the gate.
- **Medium / High risk** (core engine in `crates/gpui-android-core`, `crates/gpui-android-layout`, `crates/gpui-android-wire`, JNI/host in `android/host`, lifecycle, concurrency, CI/release): **1 thorough pass**.
  - Round 2+ must be **diff-only** against round 1 findings — do not re-review unchanged code for new nits.
  - Hard cap: **2 rounds** (3 max for high-risk changes). If unresolved after the cap, stop and escalate to a human.

## Automated Reviewer Model Preference

- Prefer `Claude Opus 5.6` (`effort: "high"`, or `"xhigh"` for High-risk PRs) running in a fresh, read-only context (`isolation: "shared"`) for automated PR review loops.
