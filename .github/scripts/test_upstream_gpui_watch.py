#!/usr/bin/env python3
"""Unit tests for the upstream gpui watch, with crates.io and gh replaced."""

from __future__ import annotations

from contextlib import redirect_stdout
import io
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest import mock
from urllib.error import HTTPError, URLError

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import upstream_gpui_watch as watch  # noqa: E402


class SyncedVersionTest(unittest.TestCase):
    def test_reads_the_repos_upstream_diff_default(self) -> None:
        self.assertRegex(watch.synced_version(), r"^\d+\.\d+\.\d+$")

    def test_rejects_a_script_without_a_versioned_default(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "upstream-diff.sh"
            script.write_text('from_ref="${1:-origin/main}"\n', encoding="utf-8")
            with self.assertRaises(ValueError):
                watch.synced_version(script)


class MainTest(unittest.TestCase):
    def run_main(
        self,
        latest: str | Exception,
        open_titles: set[str] = frozenset(),
        argv: list[str] | None = None,
    ) -> tuple[int, str, mock.Mock]:
        fetch = mock.Mock(side_effect=[latest] if isinstance(latest, str) else latest)
        create = mock.Mock()
        out = io.StringIO()
        with (
            mock.patch.object(watch, "synced_version", return_value="0.3.0"),
            mock.patch.object(watch, "latest_stable", fetch),
            mock.patch.object(watch, "open_issue_titles", return_value=set(open_titles)),
            mock.patch.object(watch, "create_issue", create),
            redirect_stdout(out),
        ):
            code = watch.main(argv or [])
        return code, out.getvalue(), create

    def test_up_to_date_opens_nothing(self) -> None:
        code, out, create = self.run_main("0.3.0")
        self.assertEqual(code, 0)
        self.assertIn("is synced", out)
        create.assert_not_called()

    def test_compares_versions_numerically(self) -> None:
        _, _, create = self.run_main("0.10.0")
        create.assert_called_once()

    def test_newer_release_opens_an_issue_with_the_diff_command(self) -> None:
        code, _, create = self.run_main("0.4.0")
        self.assertEqual(code, 0)
        title, body = create.call_args.args
        self.assertEqual(title, "chore(upstream): sync upstream gpui 0.4.0")
        self.assertIn("## Scope", body)
        self.assertIn("## Acceptance Criteria", body)
        self.assertIn("bash scripts/upstream-diff.sh v0.3.0 v0.4.0", body)

    def test_open_issue_for_the_version_is_not_duplicated(self) -> None:
        code, out, create = self.run_main("0.4.0", {watch.issue_title("0.4.0")})
        self.assertEqual(code, 0)
        self.assertIn("already tracks", out)
        create.assert_not_called()

    def test_dry_run_prints_the_issue_without_opening_it(self) -> None:
        code, out, create = self.run_main("0.4.0", argv=["--dry-run"])
        self.assertEqual(code, 0)
        self.assertIn("Would open: chore(upstream): sync upstream gpui 0.4.0", out)
        create.assert_not_called()

    def test_crates_io_errors_fail_without_opening_an_issue(self) -> None:
        errors = [
            HTTPError(watch.CRATE_URL, 503, "Service Unavailable", {}, None),
            URLError("network unreachable"),
            TimeoutError("timed out"),
            KeyError("max_stable_version"),
        ]
        for error in errors:
            with self.subTest(error=type(error).__name__):
                code, out, create = self.run_main(error)
                self.assertEqual(code, 1)
                self.assertIn("::error::", out)
                create.assert_not_called()


@unittest.skipIf(sys.platform == "win32" or not shutil.which("bash"), "needs a POSIX bash")
class CreateIssueTest(unittest.TestCase):
    def test_new_issue_sh_accepts_the_issue(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            args_file = Path(tmp) / "args"
            gh = Path(tmp) / "gh"
            gh.write_text(f'#!/usr/bin/env bash\nprintf "%s\\n" "$@" > "{args_file.as_posix()}"\necho https://example.test/1\n')
            gh.chmod(0o755)
            with mock.patch.dict(os.environ, {"PATH": f"{tmp}{os.pathsep}{os.environ['PATH']}"}):
                watch.create_issue(watch.issue_title("0.4.0"), watch.issue_body("0.3.0", "0.4.0"))
            args = args_file.read_text().splitlines()
        self.assertEqual(args[:2], ["issue", "create"])
        self.assertIn("type:chore", args)
        self.assertIn("area:tooling", args)


if __name__ == "__main__":
    unittest.main()
