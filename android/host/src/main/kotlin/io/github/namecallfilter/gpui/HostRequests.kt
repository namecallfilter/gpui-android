package io.github.namecallfilter.gpui

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

internal class HostRequests(private val answers: Answers) {
	interface Answers {
		fun reply(request: Long, value: String)

		fun replyBytes(request: Long, value: ByteArray)

		fun streamItem(request: Long, value: String)

		fun streamItemBytes(request: Long, value: ByteArray)

		fun streamEnded(request: Long)

		fun notRegistered(request: Long, name: String)

		fun coded(request: Long, exception: HostCallException)

		fun failed(request: Long, exception: Exception)
	}

	private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
	private val running = HashMap<Long, Job>()

	fun call(request: Long, name: String, arguments: String) = start(request) {
		val method = GpuiHost.method(name) ?: return@start answers.notRegistered(request, name)
		when (val value = method(parse(arguments))) {
			is ByteArray -> answers.replyBytes(request, value)
			else -> answers.reply(request, json(value))
		}
	}

	fun openStream(request: Long, name: String, arguments: String) = start(request) {
		val stream = GpuiHost.stream(name) ?: return@start answers.notRegistered(request, name)
		stream(parse(arguments)).collect {
			when (it) {
				is ByteArray -> answers.streamItemBytes(request, it)
				else -> answers.streamItem(request, json(it))
			}
		}
		answers.streamEnded(request)
	}

	// Dispatchers.Main preserves FIFO launch order, so start() always runs before cancel() for a given request.
	fun cancel(request: Long) {
		scope.launch { running[request]?.cancel() }
	}

	private fun start(request: Long, run: suspend () -> Unit) {
		scope.launch {
			running[request] = coroutineContext.job
			try {
				run()
			} catch (e: Exception) {
				// Rethrow request cancellation while still reporting TimeoutCancellationException from user code as a failure.
				ensureActive()
				if (e is HostCallException) answers.coded(request, e) else answers.failed(request, e)
			} finally {
				running.remove(request)
			}
		}
	}

	// Rust unit structs serialize as "null".
	private fun parse(json: String) = if (json == "null") JSONObject() else JSONObject(json)

	private fun json(value: Any?): String {
		val wrapped = if (value == Unit) JSONObject.NULL else JSONObject.wrap(value)
		// org.json only serializes containers, so wrap scalars in a single-element JSONArray and strip brackets.
		val array: String? = wrapped?.let { JSONArray().put(it).toString() }
		return requireNotNull(array) { "a value of ${value?.javaClass?.name} has no JSON" }.removeSurrounding("[", "]")
	}
}
