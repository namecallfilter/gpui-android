#!/usr/bin/env python3
"""Open a sync issue when crates.io has a stable gpui newer than the release the adapted files follow.

The synced release is the default `from_ref` of scripts/upstream-diff.sh.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
from urllib.error import URLError
from urllib.request import Request, urlopen

CRATE_URL = "https://crates.io/api/v1/crates/gpui"
# crates.io refuses requests without a User-Agent that identifies the client: https://crates.io/data-access
USER_AGENT = "gpui-android-upstream-watch (https://github.com/namecallfilter/gpui-android)"
SCRIPT_DIR = Path(__file__).resolve().parent
UPSTREAM_DIFF = SCRIPT_DIR.parents[1] / "scripts" / "upstream-diff.sh"
FROM_REF_RE = re.compile(r'^from_ref="\$\{1:-v(\d+\.\d+\.\d+)\}"$', re.MULTILINE)


def synced_version(script: Path = UPSTREAM_DIFF) -> str:
    match = FROM_REF_RE.search(script.read_text(encoding="utf-8"))
    if match is None:
        raise ValueError(f"no default from_ref like v1.2.3 in {script}")
    return match[1]


def latest_stable() -> str:
    request = Request(CRATE_URL, headers={"User-Agent": USER_AGENT, "Accept": "application/json"})
    with urlopen(request, timeout=30) as response:
        return json.load(response)["crate"]["max_stable_version"]


def parse_version(version: str) -> tuple[int, ...]:
    return tuple(int(part) for part in version.split("."))


def issue_title(version: str) -> str:
    return f"chore(upstream): sync upstream gpui {version}"


def issue_body(synced: str, latest: str) -> str:
    command = f"bash scripts/upstream-diff.sh v{synced} v{latest}"
    return f"""## Scope

gpui {latest} is on crates.io (https://crates.io/crates/gpui/{latest}). The files that `crates/gpui-android-core` \
adapts follow gpui {synced}. List the upstream commits that touch them with:

```bash
{command}
```

## Acceptance Criteria

- Port what applies from the commits that `{command}` lists.
- Update the adapted files' `Adapted from gpui {synced}` header comments and the default `from_ref` in \
`scripts/upstream-diff.sh` to v{latest}.
- Bump GPUI's own crates in the workspace `Cargo.toml` and update the compatibility section of the `gpui-android` \
crate docs.
- Render gpui {latest}'s API with `python3 .github/scripts/public_api.py --gpui`, then port each item that \
`python3 .github/scripts/public_api.py --check` reports, or list it in `api/gpui/differences.txt` with a reason.
"""


def open_issue_titles() -> set[str]:
    output = subprocess.run(
        ["gh", "issue", "list", "--state", "open", "--label", "type:chore", "--limit", "1000", "--json", "title"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return {issue["title"] for issue in json.loads(output)}


def create_issue(title: str, body: str) -> None:
    subprocess.run(
        [
            "bash", str(SCRIPT_DIR / "new-issue.sh"),
            "--title", title,
            "--type", "chore",
            "--area", "tooling",
            "--backlog",
            "--body", body,
        ],
        check=True,
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="Print the issue instead of opening it")
    args = parser.parse_args(argv)

    synced = synced_version()
    try:
        latest = latest_stable()
    except (URLError, TimeoutError, KeyError, ValueError) as error:
        print(f"::error::Could not read gpui's latest stable version from {CRATE_URL}: {error}")
        return 1

    if parse_version(latest) <= parse_version(synced):
        print(f"gpui {synced} is synced and is the latest stable release on crates.io ({latest})")
        return 0

    title = issue_title(latest)
    if title in open_issue_titles():
        print(f"An open issue already tracks gpui {latest}: {title}")
        return 0
    if args.dry_run:
        print(f"Would open: {title}\n\n{issue_body(synced, latest)}")
        return 0
    create_issue(title, issue_body(synced, latest))
    return 0


if __name__ == "__main__":
    sys.exit(main())
