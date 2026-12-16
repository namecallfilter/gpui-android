#!/usr/bin/env python3
"""Unit tests for how droidsim.py reads a run's report, and which tests it runs in which order."""

from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import droidsim  # noqa: E402

PASSED, FAILED, IGNORED, SKIPPED = 0, -2, -3, -4
ENDED = "INSTRUMENTATION_RESULT: stream=\n\nTime: 2.263\n\nOK (1 test)\n\n\nINSTRUMENTATION_CODE: -1\n"


def status(test: str, code: int, count: int, stack: str = "") -> str:
    return (
        "INSTRUMENTATION_STATUS: class=examples.CounterTest\n"
        f"INSTRUMENTATION_STATUS: numtests={count}\n"
        + (f"INSTRUMENTATION_STATUS: stack={stack}\n" if stack else "")
        + f"INSTRUMENTATION_STATUS: stream=\nexamples.CounterTest:\nINSTRUMENTATION_STATUS: test={test}\n"
        f"INSTRUMENTATION_STATUS_CODE: {code}\n"
    )


def run(*endings: int, stack: str = "") -> str:
    count = len(endings)
    return "".join(
        status(f"test{index}", 1, count) + status(f"test{index}", code, count, stack if code else "")
        for index, code in enumerate(endings)
    )


class ReportTests(unittest.TestCase):
    def problems(self, output: str) -> list[str]:
        return droidsim.read_report(output).problems

    def test_a_run_whose_tests_all_passed_has_no_problems(self) -> None:
        self.assertEqual(droidsim.read_report(run(PASSED, PASSED) + ENDED), droidsim.Report(passed=2))

    def test_a_failure_is_told_with_its_whole_stack(self) -> None:
        stack = "java.lang.AssertionError: no\n\tat examples.CounterTest.test1"
        report = droidsim.read_report(run(PASSED, FAILED, stack=stack) + ENDED)
        self.assertEqual(report, droidsim.Report(1, [f"examples.CounterTest#test1 failed\n{stack}"]))

    def test_a_test_that_was_ignored_or_skipped_is_a_problem(self) -> None:
        self.assertEqual(
            self.problems(run(IGNORED, SKIPPED, PASSED) + ENDED),
            ["examples.CounterTest#test0 was ignored", "examples.CounterTest#test1 was skipped by an assumption"],
        )

    def test_a_run_of_no_tests_is_a_problem(self) -> None:
        self.assertEqual(self.problems(ENDED), ["no tests ran"])

    def test_a_run_that_stops_in_a_test_is_a_problem(self) -> None:
        self.assertEqual(
            self.problems(run(PASSED).replace("numtests=1", "numtests=2") + status("test1", 1, 2)),
            ["examples.CounterTest#test1 did not end", "1 of 2 tests ran", "the run did not come to its end"],
        )

    def test_a_run_whose_process_crashed_is_a_problem(self) -> None:
        crashed = "INSTRUMENTATION_RESULT: shortMsg=Process crashed.\nINSTRUMENTATION_CODE: 0\n"
        self.assertEqual(self.problems(run(PASSED) + crashed), ["the run did not come to its end"])

    def test_a_run_that_does_not_start_is_a_problem(self) -> None:
        failed = "INSTRUMENTATION_FAILED: gpui.counter.test/androidx.test.runner.AndroidJUnitRunner"
        self.assertEqual(self.problems(failed), [failed, "no tests ran", "the run did not come to its end"])
        self.assertEqual(self.problems(""), ["no tests ran", "the run did not come to its end"])


class PartitionTests(unittest.TestCase):
    def test_marks_on_tests_split_a_suite_and_marks_on_its_classes_leave_it_to_the_emulator(self) -> None:
        marked = "\n@EmulatorOnly(Needs.KEYBOARD)\nclass T {\n\t@Test\n\tfun a() {}\n}\n"
        mixed = "\nclass T {\n\t@EmulatorOnly(Needs.KEYBOARD)\n\t@Test\n\tfun a() {}\n\n\t@Test\n\tfun b() {}\n}\n"
        plain = "\nclass T {\n\t@Test\n\tfun a() {}\n}\n"
        suites = {"Counter": [plain], "Form": [marked], "Gallery": [marked, plain], "Text": [mixed]}
        with tempfile.TemporaryDirectory() as directory:
            shared = Path(directory, "androidTest")
            shared.mkdir()
            (shared / "EmulatorOnly.kt").write_text("annotation class EmulatorOnly", encoding="utf-8")
            for name, classes in suites.items():
                suite = Path(directory, f"androidTest{name}", "kotlin")
                suite.mkdir(parents=True)
                for index, source in enumerate(classes):
                    (suite / f"T{index}Test.kt").write_text(source, encoding="utf-8")
            self.assertEqual(
                droidsim.partition(Path(directory)),
                (["counter", "gallery", "text"], ["form", "gallery", "text"]),
            )


class ScheduleTests(unittest.TestCase):
    def test_a_large_suite_is_split_and_the_runs_with_the_most_tests_go_first(self) -> None:
        suites = {"Counter": 3, "Gallery": 2 * droidsim.TESTS_PER_RUN + 1, "Text": droidsim.TESTS_PER_RUN}
        with tempfile.TemporaryDirectory() as directory:
            for name, count in suites.items():
                suite = Path(directory, f"androidTest{name}", "kotlin")
                suite.mkdir(parents=True)
                (suite / f"{name}Test.kt").write_text("\t@Test\n\tfun a() {}\n" * count, encoding="utf-8")
            runs = droidsim.schedule(list(map(str.lower, suites)), sources=Path(directory))
            shards = [droidsim.schedule(list(map(str.lower, suites)), (k, 3), Path(directory)) for k in (1, 2, 3)]
        self.assertEqual(
            [(run.name, run.arguments()) for run in runs],
            [
                ("text", []),
                ("gallery-1-of-3", ["-e", "numShards", "3", "-e", "shardIndex", "0"]),
                ("gallery-2-of-3", ["-e", "numShards", "3", "-e", "shardIndex", "1"]),
                ("gallery-3-of-3", ["-e", "numShards", "3", "-e", "shardIndex", "2"]),
                ("counter", []),
            ],
        )
        self.assertEqual([len(shard) for shard in shards], [2, 2, 1])
        self.assertEqual({run for shard in shards for run in shard}, set(runs))


if __name__ == "__main__":
    unittest.main()
