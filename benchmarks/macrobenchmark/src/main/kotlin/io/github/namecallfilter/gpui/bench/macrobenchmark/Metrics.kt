package io.github.namecallfilter.gpui.bench.macrobenchmark

import androidx.benchmark.macro.BaselineProfileMode
import androidx.benchmark.macro.CompilationMode
import androidx.benchmark.macro.ExperimentalMetricApi
import androidx.benchmark.macro.FrameTimingMetric
import androidx.benchmark.macro.Metric
import androidx.benchmark.macro.TraceMetric
import androidx.benchmark.macro.TraceSectionMetric
import androidx.benchmark.traceprocessor.TraceProcessor

const val ITERATIONS = 10

val Compilation = CompilationMode.Partial(BaselineProfileMode.Require)

// App sections use Sum rather than Average because a journey may skip them (e.g. gpui sheet drags emit no batch).
@OptIn(ExperimentalMetricApi::class)
fun frameMetrics(app: App): List<Metric> {
	val sections = listOf(TraceSectionMetric("Choreographer#doFrame%", TraceSectionMetric.Mode.Average, "doFrame")) +
		app.sections.map { TraceSectionMetric(it, TraceSectionMetric.Mode.Sum) }
	return listOf(FrameTimingMetric(), JankMetric()) + sections
}

// Excludes inputs superseded by the next input before views apply the change (so tap downs are mostly excluded).
// For gpui, local EditText edits (`gpui:text`, e.g. via InputConnection#commitText) whose render emits no batch
// (`gpui:submit`) already updated the view, so latency measures from `deliverInputEvent` to the first `DrawFrame`
// after `gpui:text`.
@OptIn(ExperimentalMetricApi::class)
class InputToDrawMetric(private val app: App) : TraceMetric() {
	override fun getMeasurements(captureInfo: CaptureInfo, traceSession: TraceProcessor.Session): List<Measurement> {
		fun spans(where: String) = traceSession.query(
			"""
			select s.ts as start, s.ts + s.dur as finish, s.name as name, coalesce(s.parent_id, -1) as parent
			from slice s join thread_track tt on s.track_id = tt.id join thread t using (utid) join process p using (upid)
			where p.name = '${captureInfo.targetPackageName}' and ($where) order by s.ts
			""",
		).map { Span(it.string("name"), it.long("start"), it.long("finish"), it.long("parent")) }.toList()
		val inputs = spans("t.tid = p.pid and s.name like 'deliverInputEvent%'")
		val draws = spans("s.name like 'DrawFrame%'")
		val latencies = when (app) {
			App.Gpui -> {
				val sections = spans("s.name in ('gpui:text', 'gpui:render', 'gpui:submit', 'gpui:apply')")
				val texts = sections.filter { it.name == "gpui:text" }
				val renders = sections.filter { it.name == "gpui:render" }
				val submits = sections.filter { it.name == "gpui:submit" }
				val applies = sections.filter { it.name == "gpui:apply" }
				inputs.mapIndexedNotNull { at, input ->
					val next = inputs.getOrNull(at + 1)?.start ?: Long.MAX_VALUE
					val text = texts.firstOrNull { it.start >= input.start && it.finish <= next }
					val renderAt = renders.indexOfFirst { it.start > input.start }
					val render = renders.getOrNull(renderAt)?.takeIf { it.start <= next }
					val submit = render?.let {
						val nextRender = renders.getOrNull(renderAt + 1)?.start ?: Long.MAX_VALUE
						submits.firstOrNull { s -> s.parent == it.parent && s.start >= it.finish && s.start < nextRender }
					}
					val taken = when {
						submit != null -> {
							val apply = applies.firstOrNull { it.start > submit.start } ?: return@mapIndexedNotNull null
							if (apply.finish > next) return@mapIndexedNotNull null
							apply.finish
						}
						text != null -> text.finish
						else -> return@mapIndexedNotNull null
					}
					draws.firstOrNull { it.start >= taken }?.let { (it.finish - input.start) / 1e6 }
				}
			}
			App.Compose -> {
				val recomposes = spans("s.name = 'Recomposer:recompose'")
				inputs.mapIndexedNotNull { at, input ->
					val next = inputs.getOrNull(at + 1)?.start ?: Long.MAX_VALUE
					val recompose = recomposes.firstOrNull { it.start > input.start } ?: return@mapIndexedNotNull null
					if (recompose.finish > next) return@mapIndexedNotNull null
					draws.firstOrNull { it.start >= recompose.finish }?.let { (it.finish - input.start) / 1e6 }
				}
			}
		}
		return if (latencies.isEmpty()) emptyList() else listOf(Measurement("inputToDrawMs", latencies))
	}

	private class Span(val name: String, val start: Long, val finish: Long, val parent: Long)
}

// SurfaceFlinger frame timeline is available from Android 12 (API 31); earlier devices report empty.
@OptIn(ExperimentalMetricApi::class)
private class JankMetric : TraceMetric() {
	override fun getMeasurements(captureInfo: CaptureInfo, traceSession: TraceProcessor.Session): List<Measurement> {
		val frames = traceSession.query(
			"""
			select f.on_time_finish as on_time from actual_frame_timeline_slice f join process p using (upid)
			where p.name = '${captureInfo.targetPackageName}'
			""",
		).toList()
		if (frames.isEmpty()) return emptyList()
		val late = frames.count { it.long("on_time") == 0L }
		return listOf(Measurement("jankPercent", 100.0 * late / frames.size))
	}
}
