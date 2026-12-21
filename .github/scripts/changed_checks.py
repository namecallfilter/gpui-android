#!/usr/bin/env python3
"""Determine which CI checks a set of changed repository paths requires."""

from __future__ import annotations

import argparse
from collections.abc import Iterable
from dataclasses import dataclass
import os
from pathlib import Path
import re
import subprocess
import sys

RUST_SKIP_RE = re.compile(
    r"^(?:"
    r".*\.md"
    r"|docs/.*"
    r"|LICENSE"
    r"|android/.*"
    r"|\.github/scripts/host-checks\.sh"
    r"|\.github/scripts/(?:test_)?droidsim\.py"
    r"|\.github/scripts/(?:test_)?upstream_gpui_watch\.py"
    r"|\.github/workflows/upstream-gpui-watch\.yml"
    r"|\.github/scripts/test_changed_checks\.py"
    r")$"
)

HOST_SKIP_RE = re.compile(
    r"^(?:"
    r".*\.md"
    r"|docs/.*"
    r"|LICENSE"
    r"|api/.*"
    r"|crates/.*"
    r"|fixtures/.*"
    r"|Cargo\.toml"
    r"|Cargo\.lock"
    r"|clippy\.toml"
    r"|rustfmt\.toml"
    r"|\.github/scripts/rust-checks\.sh"
    r"|\.github/scripts/(?:test_)?public_api\.py"
    r"|\.github/scripts/(?:test_)?droidsim\.py"
    r"|\.github/scripts/(?:test_)?upstream_gpui_watch\.py"
    r"|\.github/workflows/upstream-gpui-watch\.yml"
    r"|\.github/scripts/test_changed_checks\.py"
    r")$"
)

SCRIPT_TEST_RE = re.compile(
    r"^(?:"
    r"\.github/scripts/(?:test_)?(?:changed_checks|droidsim|public_api|publish_crates|upstream_gpui_watch)\.py"
    r"|scripts/upstream-diff\.sh"
    r"|\.github/workflows/ci\.yml"
    r")$"
)

# The fixtures that stand for all of them in a pull request's lint: a plain one, the largest, one with a Compose view
# and those of the plugins.
SAMPLE_FIXTURES = ("Gallery", "Hello", "Hybrid", "Video", "Webview")

LIBRARY_SOURCE_RE = re.compile(r"^(?:android/host|plugins/[^/]+/android)/src/")
FIXTURE_SOURCE_RE = re.compile(r"^android/fixtures/src/(?:main|androidTest|(?:androidTest)?(?P<fixture>[^/]+))/")


@dataclass(frozen=True)
class CheckPlan:
    run_rust: bool
    run_host: bool
    run_script_tests: bool


def classify_paths(paths: Iterable[str]) -> CheckPlan:
    cleaned = [p.strip() for p in paths if p.strip()]
    if not cleaned:
        return CheckPlan(
            run_rust=False,
            run_host=False,
            run_script_tests=False,
        )
    return CheckPlan(
        run_rust=any(not RUST_SKIP_RE.match(p) for p in cleaned),
        run_host=any(not HOST_SKIP_RE.match(p) for p in cleaned),
        run_script_tests=any(SCRIPT_TEST_RE.match(p) for p in cleaned),
    )


def fixture_lint_tasks(paths: Iterable[str]) -> list[str]:
    """Name the Gradle tasks that lint a pull request's fixtures.

    Lint checks which Android version a fixture's own calls need, and a change to the host or a plugin seldom alters
    that. But it makes Gradle lint every fixture again, which takes longer than all the other host checks.
    """
    fixtures = set(SAMPLE_FIXTURES)
    for path in paths:
        if source := FIXTURE_SOURCE_RE.match(path):
            if name := source["fixture"]:
                fixtures.add(name[0].upper() + name[1:])
        elif not LIBRARY_SOURCE_RE.match(path) and not HOST_SKIP_RE.match(path):
            return [":fixtures:lintDebug"]
    return [f":fixtures:lint{name}Debug" for name in sorted(fixtures)]


def git_changed_paths(base_ref: str, head_ref: str, cwd: str | None = None) -> list[str]:
    result = subprocess.run(
        ["git", "diff", "--name-only", base_ref, head_ref],
        cwd=cwd,
        check=True,
        capture_output=True,
        text=True,
    )
    return [line for line in result.stdout.splitlines() if line.strip()]


def classify_git_diff(base_ref: str, head_ref: str, cwd: str | None = None) -> CheckPlan:
    return classify_paths(git_changed_paths(base_ref, head_ref, cwd=cwd))


def _has_second_parent(cwd: str | None = None) -> bool:
    result = subprocess.run(
        ["git", "rev-parse", "--verify", "-q", "HEAD^2"],
        cwd=cwd,
        capture_output=True,
        text=True,
    )
    return result.returncode == 0


def _format_bool(value: bool) -> str:
    return "true" if value else "false"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", default="", help="GitHub event name (e.g. pull_request)")
    parser.add_argument("--base", default="HEAD^1", help="Base git ref for diff")
    parser.add_argument("--head", default="HEAD", help="Head git ref for diff")
    parser.add_argument(
        "--github-output",
        default=os.environ.get("GITHUB_OUTPUT", ""),
        help="Path to GITHUB_OUTPUT file (defaults to $GITHUB_OUTPUT)",
    )
    args = parser.parse_args(argv)

    if args.event and (args.event not in ("pull_request", "push") or not _has_second_parent()):
        plan = CheckPlan(
            run_rust=True,
            run_host=True,
            run_script_tests=True,
        )
        fixture_lint = [":fixtures:lintDebug"]
    else:
        paths = git_changed_paths(args.base, args.head)
        plan = classify_paths(paths)
        fixture_lint = fixture_lint_tasks(paths)

    lines = [
        f"run_rust={_format_bool(plan.run_rust)}",
        f"run_host={_format_bool(plan.run_host)}",
        f"run_script_tests={_format_bool(plan.run_script_tests)}",
        f"fixture_lint={' '.join(fixture_lint)}",
    ]

    if args.github_output:
        with Path(args.github_output).open("a", encoding="utf-8") as fh:
            for line in lines:
                fh.write(line + "\n")
    else:
        for line in lines:
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
