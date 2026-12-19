"""Prints, as Markdown, what a run of `:macrobenchmark:connectedBenchmarkAndroidTest` measured: each benchmark's metrics
from Macrobenchmark's JSON and, from the Perfetto trace of each of its iterations, the apps' frames, the main thread's
and the engine's trace sections, and, for gpui-android, how many times each frame laid its tree out and how many frames
each input took to apply. See README.md.

    uv run --no-project --with perfetto python benchmarks/analyze.py \
        benchmarks/macrobenchmark/build/outputs/connected_android_test_additional_output/benchmark/connected/<device>
"""

import json
import re
import statistics
import sys
from collections import defaultdict
from pathlib import Path

from perfetto.trace_processor import TraceProcessor

MS = 1e6
PACKAGES = {
    "Gpui": "io.github.namecallfilter.gpui.bench.gpui",
    "Compose": "io.github.namecallfilter.gpui.bench.compose",
}


def table(header, rows):
    lines = ["| " + " | ".join(header) + " |", "|" + " --- |" * len(header)]
    lines += ["| " + " | ".join(str(cell) for cell in row) + " |" for row in rows]
    return "\n".join(lines)


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(fraction * len(ordered)))]


def results(folder):
    rows = []
    for file in sorted(folder.glob("*benchmarkData.json")):
        for benchmark in json.loads(file.read_text())["benchmarks"]:
            name = f"{benchmark['className'].rsplit('.', 1)[-1]}.{benchmark['name']}"
            for metric, value in benchmark["metrics"].items():
                rows.append([name, metric, f"{value['median']:.1f} ({value['minimum']:.1f}–{value['maximum']:.1f})"])
            for metric, value in benchmark.get("sampledMetrics", {}).items():
                rows.append([name, metric, ", ".join(f"{p} {value[p]:.1f}" for p in ("P50", "P90", "P95", "P99"))])
    return table(["Benchmark", "Metric", "Median (least–greatest), or percentiles"], rows)


# A process spawned during the trace keeps zygote's name; its main thread has the last 15 chars of the package (Linux comm limit).
def process(app):
    return f"""(p.name = '{app}' or exists (select 1 from thread m where m.upid = p.upid and m.tid = p.pid
        and m.name = '{app[-15:]}'))"""


def slices(app, where):
    return f"""
        select s.id, s.ts, s.dur, s.name, s.depth, s.track_id, p.upid, t.tid = p.pid as main
        from slice s join thread_track tt on s.track_id = tt.id join thread t using (utid) join process p using (upid)
        where {process(app)} and ({where})"""


class Test:
    def __init__(self):
        self.sections = defaultdict(list)
        self.frames = []
        self.late = 0
        self.layouts = defaultdict(list)
        self.inputs = []

    def add(self, processor, app, gpui):
        named = """s.name like 'gpui:%' or s.name in ('traversal', 'measure', 'layout', 'draw', 'Record View#draw()')
            or s.name like 'Choreographer#doFrame%' or s.name like 'DrawFrame%' or s.name like 'Recomposer:%'"""
        for row in processor.query(f"""
                select case when name like 'Choreographer#doFrame%' then 'Choreographer#doFrame'
                    when name like 'DrawFrame%' then 'DrawFrame' else name end as section, dur
                from ({slices(app, named)})"""):
            self.sections[row.section].append(row.dur / MS)
        for row in processor.query(f"""
                select f.dur, f.jank_type from actual_frame_timeline_slice f join process p using (upid)
                where {process(app)} and f.layer_name like '%{app}/%'"""):
            self.frames.append(row.dur / MS)
            self.late += "App Deadline Missed" in row.jank_type
        if gpui:
            self.add_layouts(processor, app)
            self.add_inputs(processor, app)

    def add_layouts(self, processor, app):
        for row in processor.query(f"""
                select f.id, count(l.id) as n, coalesce(sum(l.dur), 0) as took
                from ({slices(app, "s.name like 'Choreographer#doFrame%' and s.depth = 0")}) f
                left join slice l on l.track_id = f.track_id and l.ts >= f.ts and l.ts < f.ts + f.dur
                    and l.name in ('gpui:layout', 'gpui:layout again')
                where f.main group by f.id"""):
            self.layouts[row.n].append(row.took / MS)

    def add_inputs(self, processor, app):
        # Excludes inputs superseded before render starts (so tap downs are mostly excluded, leaving ups),
        # and only pairs renders that submitted a wire batch (`gpui:submit`) with `gpui:apply`.
        inputs = slices(app, "s.name like 'deliverInputEvent%'") + " and t.tid = p.pid order by s.ts"
        taken = list(processor.query(inputs))
        renders = list(processor.query(f"""
            select s.ts, s.ts + s.dur as finish, coalesce(s.parent_id, -1) as parent
            from slice s join thread_track tt on s.track_id = tt.id join thread t using (utid) join process p using (upid)
            where {process(app)} and s.name = 'gpui:render' order by s.ts"""))
        submits = list(processor.query(f"""
            select s.ts, coalesce(s.parent_id, -1) as parent
            from slice s join thread_track tt on s.track_id = tt.id join thread t using (utid) join process p using (upid)
            where {process(app)} and s.name = 'gpui:submit' order by s.ts"""))
        submitted = []
        for idx, render in enumerate(renders):
            next_render = renders[idx + 1].ts if idx + 1 < len(renders) else float("inf")
            submit = next(
                (s.ts for s in submits if s.parent == render.parent and render.finish <= s.ts < next_render),
                None,
            )
            if submit is not None:
                submitted.append((render.ts, submit))
        applies = list(processor.query(slices(app, "s.name = 'gpui:apply'") + " order by s.ts"))
        starts = [row.ts for row in processor.query(slices(app, "s.name like 'Choreographer#doFrame%' and s.depth = 0"))
                  if row.main]
        for event, following in zip(taken, [*taken[1:], None]):
            pair = next((p for p in submitted if p[0] > event.ts), None)
            if pair is None or (following and pair[0] > following.ts):
                continue
            applied = next((row for row in applies if row.ts > pair[1]), None)
            if applied:
                self.inputs.append(sum(event.ts < start <= applied.ts for start in starts))

    def report(self, name):
        parts = [f"### {name}"]
        if self.frames:
            parts.append(f"{len(self.frames)} frames, {self.late} past the app's deadline; p50 "
                         f"{percentile(self.frames, 0.5):.1f} ms, p90 {percentile(self.frames, 0.9):.1f} ms, p99 "
                         f"{percentile(self.frames, 0.99):.1f} ms")
        else:
            parts.append("No frames in the frame timeline.")
        parts.append(table(["Section", "Count", "Mean ms", "Max ms"],
                           [[section, len(durations), f"{statistics.mean(durations):.2f}", f"{max(durations):.2f}"]
                            for section, durations in sorted(self.sections.items())]))
        if self.layouts:
            parts.append(table(["Layouts in a frame", "Frames", "Their layouts' longest total ms"],
                               [[n, len(took), f"{max(took):.2f}"] for n, took in sorted(self.layouts.items())]))
        if self.inputs:
            histogram = {count: self.inputs.count(count) for count in sorted(set(self.inputs))}
            parts.append("Frames from an input to the frame that applies what it changed: " + ", ".join(
                f"{count} frames ×{times}" for count, times in histogram.items()))
        return "\n\n".join(parts)


def traces(folder):
    # Trace filenames look like ScrollBenchmark_flingFeed_Gpui__iter003_<time>.perfetto-trace.
    tests = defaultdict(Test)
    for trace in sorted(folder.glob("*.perfetto-trace")):
        name = trace.name.split("__iter")[0]
        app = re.search(r"_(Gpui|Compose)\b", name).group(1)
        processor = TraceProcessor(trace=str(trace))
        try:
            tests[name].add(processor, PACKAGES[app], app == "Gpui")
        finally:
            processor.close()
    return "\n\n".join(test.report(name) for name, test in tests.items())


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    folder = Path(sys.argv[1])
    print("\n\n".join(["## Metrics", results(folder), "## Traces", traces(folder)]))


main()
