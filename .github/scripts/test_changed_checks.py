#!/usr/bin/env python3
"""Unit tests for which CI checks changed_checks.py runs for a set of changed paths."""

from __future__ import annotations

from pathlib import Path
import sys
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

from changed_checks import SAMPLE_FIXTURES, CheckPlan, classify_paths, fixture_lint_tasks  # noqa: E402


class ChangedChecksTest(unittest.TestCase):
    def test_docs_only_skips_all(self) -> None:
        plan = classify_paths(["README.md", "AGENTS.md", ".github/pull_request_template.md", "LICENSE"])
        self.assertEqual(plan, CheckPlan(False, False, False))

    def test_rust_only_skips_host(self) -> None:
        plan = classify_paths(["crates/gpui-android-core/src/lib.rs", "fixtures/hello/src/lib.rs", "Cargo.toml"])
        self.assertEqual(plan, CheckPlan(True, False, False))

    def test_android_only_skips_rust(self) -> None:
        plan = classify_paths(["android/host/src/main/kotlin/Host.kt", ".github/scripts/host-checks.sh"])
        self.assertEqual(plan, CheckPlan(False, True, False))

    def test_changed_checks_tests_only_run_script_tests(self) -> None:
        plan = classify_paths([".github/scripts/test_changed_checks.py"])
        self.assertEqual(plan, CheckPlan(False, False, True))

    def test_publish_script_runs_script_tests(self) -> None:
        self.assertTrue(classify_paths([".github/scripts/publish_crates.py"]).run_script_tests)

    def test_upstream_watch_only_runs_script_tests(self) -> None:
        plan = classify_paths([".github/scripts/upstream_gpui_watch.py", ".github/workflows/upstream-gpui-watch.yml"])
        self.assertEqual(plan, CheckPlan(False, False, True))

    def test_upstream_diff_script_runs_script_tests(self) -> None:
        self.assertTrue(classify_paths(["scripts/upstream-diff.sh"]).run_script_tests)

    def test_changed_checks_script_runs_everything(self) -> None:
        plan = classify_paths([".github/scripts/changed_checks.py"])
        self.assertEqual(plan, CheckPlan(True, True, True))

    def test_empty_diff_skips_all(self) -> None:
        self.assertEqual(classify_paths([]), CheckPlan(False, False, False))

    def test_lint_checks_the_changed_fixtures_and_the_sample_when_only_sources_change(self) -> None:
        paths = [
            "android/host/src/main/kotlin/Host.kt",
            "android/fixtures/src/androidTest/kotlin/Gestures.kt",
            "android/fixtures/src/androidTestDrag/kotlin/DragTest.kt",
            "android/fixtures/src/androidTestHello/kotlin/HelloTest.kt",
            "android/fixtures/src/bridge/kotlin/BridgeApp.kt",
            "plugins/video/android/src/main/kotlin/Video.kt",
            "crates/gpui-android-core/src/lib.rs",
        ]
        self.assertEqual(
            fixture_lint_tasks(paths),
            [f":fixtures:lint{name}Debug" for name in sorted({"Bridge", "Drag", *SAMPLE_FIXTURES})],
        )

    def test_lint_checks_every_fixture_when_its_build_or_the_checks_change(self) -> None:
        for path in (
            "android/fixtures/build.gradle.kts",
            "android/host/build.gradle.kts",
            "android/gradle.properties",
            ".github/scripts/changed_checks.py",
            ".github/workflows/ci.yml",
        ):
            with self.subTest(path):
                paths = ["android/host/src/main/kotlin/Host.kt", path]
                self.assertEqual(fixture_lint_tasks(paths), [":fixtures:lintDebug"])

    def test_the_sample_fixtures_exist(self) -> None:
        build = (SCRIPT_DIR.parents[1] / "android/fixtures/build.gradle.kts").read_text(encoding="utf-8")
        for name in SAMPLE_FIXTURES:
            self.assertIn(f'"{name.lower()}"', build)


if __name__ == "__main__":
    unittest.main()
