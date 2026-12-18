#!/usr/bin/env python3
"""Unit tests for publishing the crates, with crates.io and cargo replaced."""

from __future__ import annotations

from contextlib import redirect_stdout
from datetime import datetime, timedelta, timezone
from email.utils import format_datetime
import io
from pathlib import Path
import sys
import unittest
from unittest import mock

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import publish_crates as pc  # noqa: E402


class FakeRegistry:
    """Takes `burst` uploads, then refuses each run's next one until the script has slept."""

    def __init__(self, published: tuple[str, ...] = (), burst: int = len(pc.CRATES)) -> None:
        self.published = set(published)
        self.tokens = burst
        self.runs: list[tuple[str, ...]] = []
        self.sleeps: list[float] = []

    def is_published(self, crate: str, version: str) -> bool:
        return crate in self.published

    def sleep(self, seconds: float) -> None:
        self.sleeps.append(seconds)
        self.tokens += 1

    def run_cargo(self, *args: str) -> tuple[int, str]:
        self.runs.append(args)
        if "--dry-run" in args:
            return 0, ""
        for crate in (arg for arg in args if arg in pc.CRATES):
            if self.tokens == 0:
                retry_after = format_datetime(datetime.now(timezone.utc) + timedelta(minutes=10), usegmt=True)
                return 101, (
                    f"error: failed to publish {crate} v0.1.0 to registry at https://crates.io\n\nCaused by:\n"
                    "  the remote server responded with an error (status 429 Too Many Requests): You have published "
                    f"too many new crates in a short period of time. Please try again after {retry_after} and see "
                    "https://crates.io/docs/rate-limits for more details.\n"
                )
            self.tokens -= 1
            self.published.add(crate)
        return 0, ""


class PublishCratesTest(unittest.TestCase):
    def run_main(self, registry: FakeRegistry, *argv: str) -> int:
        with (
            mock.patch.object(pc, "workspace_version", lambda: "0.1.0"),
            mock.patch.object(pc, "is_published", registry.is_published),
            mock.patch.object(pc, "run_cargo", registry.run_cargo),
            mock.patch.object(pc.time, "sleep", registry.sleep),
            redirect_stdout(io.StringIO()),
        ):
            return pc.main(list(argv))

    def test_waits_out_the_rate_limit_and_continues_with_the_remaining_crates(self) -> None:
        burst = 5
        registry = FakeRegistry(burst=burst)
        self.assertEqual(self.run_main(registry, "v0.1.0"), 0)
        self.assertEqual(registry.published, set(pc.CRATES))
        self.assertEqual(len(registry.sleeps), len(pc.CRATES) - burst)
        for seconds in registry.sleeps:
            self.assertAlmostEqual(seconds, 605, delta=5)
        self.assertEqual([arg for arg in registry.runs[-1] if arg in pc.CRATES], ["gpui-android-preview"])

    def test_skips_published_crates(self) -> None:
        registry = FakeRegistry(published=pc.CRATES[:3])
        self.assertEqual(self.run_main(registry, "v0.1.0"), 0)
        self.assertEqual([arg for arg in registry.runs[0] if arg in pc.CRATES], list(pc.CRATES[3:]))

        self.assertEqual(self.run_main(registry, "v0.1.0"), 0)
        self.assertEqual(len(registry.runs), 1)

    def test_dry_run_uploads_nothing(self) -> None:
        registry = FakeRegistry()
        self.assertEqual(self.run_main(registry, "v0.1.0", "--dry-run"), 0)
        self.assertEqual(registry.published, set())
        self.assertIn("--dry-run", registry.runs[0])

    def test_other_failures_are_not_retried(self) -> None:
        registry = FakeRegistry()
        registry.run_cargo = mock.Mock(return_value=(101, "error: failed to verify package tarball\n"))
        self.assertEqual(self.run_main(registry, "v0.1.0"), 101)
        self.assertEqual(registry.run_cargo.call_count, 1)

    def test_refuses_a_tag_of_another_version(self) -> None:
        registry = FakeRegistry()
        self.assertEqual(self.run_main(registry, "v0.2.0"), 1)
        self.assertEqual(registry.runs, [])


if __name__ == "__main__":
    unittest.main()
