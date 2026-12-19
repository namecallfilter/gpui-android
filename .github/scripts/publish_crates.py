#!/usr/bin/env python3
"""Publish the workspace's crates to crates.io, skipping those already there at this version.

A dry run builds the crates as they would be published. A real run uploads without building them
again, so that no dependency's build script runs with the registry token in its environment.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
import json
from pathlib import Path
import re
import subprocess
import sys
import time
import tomllib
from urllib.error import HTTPError
from urllib.request import urlopen

CRATES = (
    "gpui-android-wire",
    "gpui-android-layout",
    "gpui-android-macros",
    "gpui-android-core",
    "gpui-android-material-symbols",
    "gpui-android-components",
    "gpui-android",
    "gpui-android-video",
    "gpui-android-webview",
    "gpui-android-wasm",
    "gpui-android-cli",
    "gpui-android-preview",
)

# crates.io takes 5 new crates at once and then one every 10 minutes: https://crates.io/docs/rate-limits
RETRY_AFTER_RE = re.compile(r"try again after (.+? GMT)")


def workspace_version() -> str:
    manifest = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
    return manifest["workspace"]["package"]["version"]


def is_published(crate: str, version: str) -> bool:
    try:
        with urlopen(f"https://index.crates.io/{crate[:2]}/{crate[2:4]}/{crate}") as response:
            return any(json.loads(line)["vers"] == version for line in response)
    except HTTPError as error:
        if error.code == 404:
            return False
        raise


def run_cargo(*args: str) -> tuple[int, str]:
    lines: list[str] = []
    with subprocess.Popen(
        ["cargo", *args], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8"
    ) as process:
        for line in process.stdout:
            print(line, end="", flush=True)
            lines.append(line)
    return process.returncode, "".join(lines)


def publish(version: str, dry_run: bool) -> int:
    mode = "--dry-run" if dry_run else "--no-verify"
    while crates := [crate for crate in CRATES if not is_published(crate, version)]:
        # One command for all of them: cargo uploads them in dependency order, and a dry run builds
        # them against each other although crates.io does not have them yet.
        packages = [arg for crate in crates for arg in ("--package", crate)]
        code, output = run_cargo("publish", "--locked", mode, *packages)
        if code == 0:
            return 0
        retry_after = RETRY_AFTER_RE.search(output)
        if retry_after is None:
            return code
        wait = (parsedate_to_datetime(retry_after[1]) - datetime.now(timezone.utc)).total_seconds()
        print(f"crates.io's rate limit is reached; continuing at {retry_after[1]}", flush=True)
        time.sleep(max(wait, 0) + 5)
    print(f"crates.io already has every crate at {version}")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="The release's tag, such as v0.1.0")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    version = workspace_version()
    if args.tag != f"v{version}":
        print(f"::error::Tag {args.tag} does not match version {version} in Cargo.toml")
        return 1
    return publish(version, args.dry_run)


if __name__ == "__main__":
    sys.exit(main())
