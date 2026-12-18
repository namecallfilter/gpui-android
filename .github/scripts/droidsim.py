#!/usr/bin/env python3
"""Run the fixtures' device tests on DroidSim, the API 37 simulator in Google's Android CLI.

DroidSim runs every test but those marked `@EmulatorOnly`, which the emulator runs on API 37.
It runs on x86_64 Linux with Mesa's EGL (libegl1, libgles2 and libgl1-mesa-dri), without which it draws no shadows.
On Windows the APKs are built there and DroidSim runs in WSL.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
import hashlib
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
ANDROID = ROOT / "android"
FIXTURES = ANDROID / "fixtures"
RESULTS = FIXTURES / "build/outputs/droidsim"

PACKAGE = "io.github.namecallfilter.gpui"
EMULATOR_ONLY = f"{PACKAGE}.examples.EmulatorOnly"

CLI_VERSION = "1.1.17205650"
CLI_SHA256 = "9f1f16d70fb7b760920750161a51d2b91f82af6493b04b8c06c6cad938d7bd3d"
CLI_ENVIRONMENT = {**os.environ, "ANDROID_CLI_APKSIM": "1"}

# What `am instrument -r` says of a test as it starts and ends, and of a run that came to its end.
STARTED, PASSED = 1, 0
ENDINGS = {-1: "failed", -2: "failed", -3: "was ignored", -4: "was skipped by an assumption"}
RUN_ENDED = -1

# `gallery` has a quarter of all the tests, and one run of them would outlast all that goes on beside it.
TESTS_PER_RUN = 60

# DroidSim draws in software. With 4 runs on a GitHub runner's 4 cores, the tests of what keeps moving timed out.
CORES_PER_RUN = 4


@dataclass
class Report:
    passed: int = 0
    problems: list[str] = field(default_factory=list)


def read_report(output: str) -> Report:
    """Read the output of `am instrument -r`, as DroidSim exits with 0 whatever the tests did."""
    report = Report()
    status: dict[str, str] = {}
    key = ""
    expected = ended = 0
    running = run_ended = None
    for line in output.splitlines():
        kind, _, value = line.partition(": ")
        if kind == "INSTRUMENTATION_STATUS":
            key, _, status[key] = value.partition("=")
        elif kind == "INSTRUMENTATION_STATUS_CODE":
            code = int(value)
            test = f"{status.get('class')}#{status.get('test')}"
            expected = int(status.get("numtests", 0))
            running = test if code == STARTED else None
            if code == PASSED:
                report.passed += 1
            elif code != STARTED:
                ending = ENDINGS.get(code, f"ended with {code}")
                report.problems.append(f"{test} {ending}\n{status.get('stack', '')}".rstrip())
            ended += code != STARTED
            status, key = {}, ""
        elif kind == "INSTRUMENTATION_CODE":
            run_ended = int(value)
        elif line.startswith("INSTRUMENTATION_"):
            key = ""
            if kind != "INSTRUMENTATION_RESULT":
                report.problems.append(line)
        elif key:
            status[key] += f"\n{line}"
    if running:
        report.problems.append(f"{running} did not end")
    if ended != expected:
        report.problems.append(f"{ended} of {expected} tests ran")
    if not ended:
        report.problems.append("no tests ran")
    if run_ended != RUN_ENDED:
        report.problems.append("the run did not come to its end")
    return report


def partition(sources: Path = FIXTURES / "src") -> tuple[list[str], list[str]]:
    """Name the suites with tests for DroidSim, and those with tests marked `@EmulatorOnly`."""
    droidsim, emulator = [], []
    for suite in sorted(sources.glob("androidTest?*")):
        tests = [path.read_text(encoding="utf-8") for path in suite.rglob("*Test.kt")]
        name = suite.name.removeprefix("androidTest")
        name = name[0].lower() + name[1:]
        # A mark on a class starts its line.
        if not all(re.search("^@EmulatorOnly", test, re.M) for test in tests):
            droidsim.append(name)
        if any("@EmulatorOnly" in test for test in tests):
            emulator.append(name)
    return droidsim, emulator


@dataclass(frozen=True)
class Run:
    """The tests of a suite that one instance of DroidSim runs: one of `parts` equal parts of them."""

    suite: str
    tests: int
    part: int
    parts: int

    @property
    def name(self) -> str:
        return self.suite if self.parts == 1 else f"{self.suite}-{self.part + 1}-of-{self.parts}"

    def arguments(self) -> list[str]:
        if self.parts == 1:
            return []
        return ["-e", "numShards", str(self.parts), "-e", "shardIndex", str(self.part)]


def parse_shard(text: str) -> tuple[int, int]:
    shard, shards = map(int, text.split("/"))
    if not 1 <= shard <= shards:
        raise ValueError
    return shard, shards


def schedule(suites: list[str], shard: tuple[int, int] = (1, 1), sources: Path = FIXTURES / "src") -> list[Run]:
    """Split the large suites, and name the runs of one shard with the most tests first, so that none starts last."""
    runs = []
    for suite in suites:
        directory = sources / f"androidTest{suite[0].upper()}{suite[1:]}"
        tests = sum(path.read_text(encoding="utf-8").count("@Test") for path in directory.rglob("*Test.kt"))
        parts = max(1, math.ceil(tests / TESTS_PER_RUN))
        runs += [Run(suite, math.ceil(tests / parts), part, parts) for part in range(parts)]
    runs.sort(key=lambda run: -run.tests)
    return runs[shard[0] - 1 :: shard[1]]


def variant(suite: str) -> str:
    return f"{suite[0].upper()}{suite[1:]}Debug"


def build(suites: list[str]) -> None:
    gradlew = ANDROID / ("gradlew.bat" if os.name == "nt" else "gradlew")
    tasks = [f":fixtures:assemble{variant(suite)}{kind}" for suite in suites for kind in ("", "AndroidTest")]
    subprocess.run([gradlew, *tasks, "-Pabis=x86_64"], cwd=ANDROID, check=True)


def install_cli() -> Path:
    cache = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    cli = cache / "gpui-android/android-cli" / CLI_VERSION / "android"
    if not cli.exists():
        url = f"https://dl.google.com/android/cli/{CLI_VERSION}/linux_x86_64/android"
        with urllib.request.urlopen(url) as response:
            binary = response.read()
        if hashlib.sha256(binary).hexdigest() != CLI_SHA256:
            raise SystemExit(f"{url} is not the Android CLI that this script pins")
        cli.parent.mkdir(parents=True, exist_ok=True)
        part = cli.with_suffix(f".{os.getpid()}")
        part.write_bytes(binary)
        part.chmod(0o755)
        part.rename(cli)
    # Its first run downloads the simulator, which several runs at once do into the same files.
    subprocess.run([cli, "--no-metrics", "apksim", "--", "version"], env=CLI_ENVIRONMENT, check=True)
    return cli


def gradle_arguments() -> list[str]:
    """Read what Gradle passes to the test runner in its own runs, such as the time limit of a test."""
    script = (FIXTURES / "build.gradle.kts").read_text(encoding="utf-8")
    arguments = re.findall(r'testInstrumentationRunnerArguments\["(.+?)"\] = "(.+?)"', script)
    return [word for name, value in arguments for word in ("-e", name, value)]


def run_tests(cli: Path, run: Run) -> Report:
    suite = run.suite
    instance = f"gpui-android-{run.name}-{os.getpid()}"
    apks = FIXTURES / "build/outputs/apk"
    with (RESULTS / f"{run.name}.log").open("w", encoding="utf-8") as log:

        def apksim(*args: str | Path) -> str:
            return subprocess.run(
                [cli, "--no-metrics", "apksim", "--", *args],
                env=CLI_ENVIRONMENT,
                stdout=subprocess.PIPE,
                stderr=log,
                text=True,
                errors="replace",
            ).stdout

        try:
            for apk in (
                apks / suite / f"debug/fixtures-{suite}-debug.apk",
                apks / "androidTest" / suite / f"debug/fixtures-{suite}-debug-androidTest.apk",
            ):
                installed = apksim("install", "--instance", instance, apk)
                if not installed.startswith("Success"):
                    return Report(problems=[f"{apk} was not installed: {installed}".rstrip()])
            output = apksim(
                *("am", "--instance", instance, "instrument", "-w", "-r", "--timeout", "900"),
                *gradle_arguments(),
                *run.arguments(),
                *("-e", "notAnnotation", EMULATOR_ONLY, f"{PACKAGE}.{suite}.test"),
            )
        finally:
            apksim("reset", instance)
    (RESULTS / f"{run.name}.txt").write_text(output, encoding="utf-8")
    return read_report(output)


def main(argv: list[str] | None = None) -> int:
    droidsim, emulator = partition()
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("suites", nargs="*", metavar="suite", help="a fixture, such as counter (default: all of them)")
    parser.add_argument(
        "-j",
        "--jobs",
        type=int,
        default=max(1, (os.cpu_count() or 1) // CORES_PER_RUN),
        help=f"how many runs go on at once (default: one for every {CORES_PER_RUN} cores, here %(default)s)",
    )
    parser.add_argument(
        "--shard",
        type=parse_shard,
        default="1/1",
        metavar="K/N",
        help="run the K-th of N shares of the tests, and build their fixtures alone",
    )
    parser.add_argument("--no-build", action="store_true", help="run the APKs that the last build made")
    parser.add_argument(
        "--emulator-args",
        action="store_true",
        help="print the Gradle arguments that run the tests marked @EmulatorOnly on an emulator, and do nothing else",
    )
    args = parser.parse_args(argv)
    if args.emulator_args:
        tasks = [f":fixtures:connected{variant(suite)}AndroidTest" for suite in emulator]
        print(*tasks, f"-Pandroid.testInstrumentationRunnerArguments.annotation={EMULATOR_ONLY}")
        return 0
    if unknown := set(args.suites) - set(droidsim):
        parser.error(f"DroidSim runs no tests of {', '.join(sorted(unknown))}. It runs those of {', '.join(droidsim)}.")
    runs = schedule(args.suites or droidsim, args.shard)
    suites = sorted({run.suite for run in runs})
    if not args.no_build:
        build(suites)
    if os.name == "nt":
        script = Path(__file__).resolve().relative_to(ROOT).as_posix()
        options = ["--no-build", f"--jobs={args.jobs}", f"--shard={args.shard[0]}/{args.shard[1]}", *args.suites]
        return subprocess.run(["wsl.exe", "--exec", "python3", script, *options], cwd=ROOT).returncode

    cli = install_cli()
    RESULTS.mkdir(parents=True, exist_ok=True)

    def test(run: Run) -> Report:
        start = time.monotonic()
        report = run_tests(cli, run)
        result = "FAILED" if report.problems else "ok"
        lines = [f"{result:6} {run.name}: {report.passed} tests passed in {time.monotonic() - start:.0f} s"]
        lines += [re.sub("^", "    ", problem, flags=re.M) for problem in report.problems]
        print("\n".join(lines), flush=True)
        return report

    with ThreadPoolExecutor(args.jobs) as pool:
        reports = list(pool.map(test, runs))
    failed = [run.name for run, report in zip(runs, reports) if report.problems]
    print(f"{sum(report.passed for report in reports)} tests passed in {len(suites)} suites.")
    if failed:
        print(f"{len(failed)} of {len(runs)} runs failed: {', '.join(failed)}. Their logs are in {RESULTS}.")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
