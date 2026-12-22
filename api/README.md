# Public API

Each `<package>.txt` is the public API of a published crate, one item per line, as `cargo-public-api` renders it. A
pull request that changes the API changes its file, so the change shows in review. Write the files again with
`python3 .github/scripts/public_api.py`. CI runs it with `--check`. Impls of auto traits, such as `Send` and `Sync`, are
left out, as they would add several lines to each type.

`gpui/<version>.txt` is GPUI's public API at the release that `gpui-android-core` follows, with its `test-support`
feature, written with `--gpui`. The items that GPUI re-exports from its own crates, such as `Task`, are listed under
GPUI's paths, and those that the core re-exports from the crates published here, such as `LineJoin`, are compared under
the core's. A re-export of a macro, a glob or a crate, or of a crate that both use, such as `anyhow`, needs only an
item of that name here.
`gpui/differences.txt` names each of its items that `gpui-android-core` lacks or has with another signature, below
the reason: `desktop: …`, `different: …`, `replaced by …` or `not ported: #<issue>`. `--check` fails for a difference
that the list doesn't name and for an entry that is no longer one.

## Where each area stands

What an app can build from the public API alone, by area. Bring it up to date before each minor release.

| Area | Standing | Open issues |
|---|---|---|
| Flex, grid and absolute layout | Good; no layout of an app's own | #892 |
| Lists | Good in one direction, and can follow their end | #880, #902 |
| Scrolling | One axis, few queries | #881, #900 |
| Taps, drags and pinches | Good, but touches aren't shared, and there is no drag and drop between elements | #891, #904 |
| Raw pointers | One sample per frame, with no time | #901 |
| Text | Good styling, but no measurements and one selection per text | #882, #883, #884, #897 |
| Drawing | One `Brush` for text and canvas paths, but not yet for backgrounds and borders; no masks or blend modes; some styles do nothing | #876, #877, #899 |
| Transforms and animation | 2D about the center; per element, not across layouts | #890, #893, #896 |
| Images | Good | #878, #889 |
| Focus and keys | Good | #885 |
| Platform services | Good through the host's Kotlin | #898 |
| Design-system neutrality | Material's looks in the host's lists | #879 |
