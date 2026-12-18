#!/usr/bin/env bash
set -euo pipefail

# Prints upstream zed-industries/gpui commits that touch the files that crates/gpui-android-core adapts. Each adapted
# file names its upstream files in its header comment, such as "Adapted from gpui 0.3.0, `src/app.rs`".
# Usage: bash scripts/upstream-diff.sh [from_ref] [to_ref]
# from_ref defaults to the release that the adapted files are from. Sync once per upstream release: port what applies,
# update the header comments and this default, and bump GPUI's own crates in the workspace Cargo.toml.
# .github/scripts/upstream_gpui_watch.py reads this default as the synced release.

from_ref="${1:-v0.3.0}"
to_ref="${2:-origin/main}"

repo_root=$(git rev-parse --show-toplevel)
cache_dir="${XDG_CACHE_HOME:-${TMPDIR:-/tmp}}/gpui-android-upstream-gpui"

if [[ ! -d "$cache_dir/.git" ]]; then
	git clone --filter=blob:none --no-checkout https://github.com/zed-industries/gpui.git "$cache_dir"
else
	git -C "$cache_dir" fetch --tags origin
fi

mapfile -t raw_paths < <(
	git -C "$repo_root" grep -l -E 'gpui [0-9]+\.[0-9]+\.[0-9]+' -- crates/gpui-android-core/src |
		while read -r file; do
			awk '/^\/\/($|[^!\/])/ { print; next } { exit }' "$repo_root/$file"
		done |
		grep -oE '`src/[a-zA-Z0-9_./-]+\.rs`' | tr -d '`' | sort -u
)

paths=("${raw_paths[@]/#/crates/gpui/}")

echo "=== Upstream GPUI commits ($from_ref..$to_ref) touching adapted files (${#raw_paths[@]} tracked paths) ==="
git -C "$cache_dir" log --oneline "$from_ref..$to_ref" -- "${paths[@]}"

echo ""
echo "=== Upstream release notes changes ($from_ref..$to_ref) ==="
git -C "$cache_dir" log --oneline "$from_ref..$to_ref" -- "release_notes*" "CHANGELOG*" "docs/*" || true
