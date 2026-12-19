package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.Application
import android.content.Context
import android.content.Intent
import android.media.session.MediaSession
import android.os.Bundle
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * Bridge between the Rust application and host Android code for registered methods, event streams,
 * intents, panics, and Rust-hosted app calls.
 *
 * Register methods and streams before the app invokes them (for example, in `Application.onCreate`)
 * from any thread. Re-registering an existing name replaces it for subsequent requests. Method and
 * stream namespaces are app-wide, so libraries should prefix their names; the `gpui.` prefix is
 * reserved for the host.
 *
 * ```kotlin
 * GpuiHost.registerMethod("com.example.confirm") { arguments ->
 *     GpuiHost.withActivity { activity -> confirm(activity, arguments.getString("question")) }
 * }
 * GpuiHost.registerStream("com.example.battery") { batteryLevels(application) }
 * ```
 */
object GpuiHost {
	private val methods = ConcurrentHashMap<String, suspend (JSONObject) -> Any?>()
	private val streams = ConcurrentHashMap<String, (JSONObject) -> Flow<Any?>>()

	// Ordered by most recently shown; accessed on the main thread only.
	private val activities = LinkedHashMap<Activity, ShownActivity>()

	private var watchingActivities = false

	// Single process-wide callback so detached GpuiViews are not retained until Activity destruction.
	private val lifecycle = object : Application.ActivityLifecycleCallbacks {
		override fun onActivityPostCreated(activity: Activity, savedInstanceState: Bundle?) {
			if (activity in activities) SavedState.app.restore(savedInstanceState?.getString(SavedState.KEY))
		}

		override fun onActivityStarted(activity: Activity) = started(activity, true)

		override fun onActivityStopped(activity: Activity) = started(activity, false)

		override fun onActivityResumed(activity: Activity) = resumed(activity, true)

		override fun onActivityPaused(activity: Activity) = resumed(activity, false)

		override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) {
			if (activity in activities) SavedState.app.kept?.let { outState.putString(SavedState.KEY, it) }
		}

		override fun onActivityDestroyed(activity: Activity) = destroyed(activity)

		override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit

		private fun started(activity: Activity, started: Boolean) {
			val shown = activities[activity] ?: return
			shown.started = started
			GpuiView.activityStarted(activity, started)
		}

		private fun resumed(activity: Activity, resumed: Boolean) {
			val shown = activities[activity] ?: return
			shown.resumed = resumed
			GpuiView.activityResumed(activity, resumed)
		}
	}

	/**
	 * Registers [method] as the handler for Rust `App::call_host` calls targeting `HostMethod` [name].
	 *
	 * Invoked on the main thread; switch dispatchers with `withContext` for blocking work. Return
	 * `null`, `Unit`, or any value accepted by [JSONObject.wrap] (boolean, number, string, list, map,
	 * or [JSONObject]), or a [ByteArray], whose bytes reach a Rust `Output` of `HostBytes` without
	 * JSON. Throwing an exception fails the call on the Rust side, with the code of a
	 * [HostCallException].
	 *
	 * Calls may outlive a single Activity, so access an Activity only inside [withActivity]. Dropping
	 * the Rust future cancels the coroutine; use `suspendCancellableCoroutine` to clean up callbacks.
	 */
	fun registerMethod(name: String, method: suspend (arguments: JSONObject) -> Any?) {
		methods[name] = method
	}

	/**
	 * Registers [stream] as the handler for Rust `App::open_host_stream` calls targeting `HostStream` [name].
	 *
	 * Invoked and collected on the main thread until the flow completes or the Rust side drops the
	 * stream (cancelling collection; release resources in `callbackFlow`'s `awaitClose`). Emitted
	 * values follow the same JSON-wrapping rules as [registerMethod] and are delivered without
	 * dropping items. Throwing an exception fails the stream.
	 */
	fun registerStream(name: String, stream: (arguments: JSONObject) -> Flow<Any?>) {
		streams[name] = stream
	}

	/**
	 * Runs [block] on the main thread with the Activity currently (or most recently) showing the app.
	 *
	 * Cancelled if that Activity is destroyed before [block] completes (for example, on configuration
	 * change), allowing [block] to dismiss Activity-scoped UI such as dialogs.
	 *
	 * @throws NoActivityException if no Activity is active or it is destroyed before [block] returns
	 *   (mapped to `HostError::NoActivity` in Rust).
	 */
	suspend fun <T> withActivity(block: suspend (Activity) -> T): T = withContext(Dispatchers.Main.immediate) {
		val alive = activities.values.lastOrNull()?.work ?: throw NoActivityException()
		// Run under the Activity's job (not the caller's) so destruction cancels it, and look up the
		// Activity dynamically rather than capturing it in callbacks that may outlive the work.
		val work = async(alive) { block(activities.entries.first { it.value.work === alive }.key) }
		try {
			work.await()
		} catch (e: CancellationException) {
			work.cancel()
			ensureActive()
			throw if (alive.isActive) e else NoActivityException()
		}
	}

	/**
	 * Token of the active media session configured via Rust `App::set_media_session`, or `null` when
	 * inactive. Intended for media notifications and `MediaController`. Must be read on the main thread.
	 */
	val mediaSessionToken: MediaSession.Token? get() = MediaSessions.session?.sessionToken

	/**
	 * Handler invoked on the panicking thread when Rust code panics, just before the process aborts.
	 *
	 * Defaults to forwarding [RustPanic] to the thread's uncaught exception handler so crash reporters
	 * (such as Crashlytics or Sentry) record it before Android terminates the process. Override in
	 * `Application.onCreate` for custom reporting. Returning from this handler aborts the process.
	 */
	@Volatile
	var onPanic: (RustPanic) -> Unit = { panic ->
		val thread = Thread.currentThread()
		thread.uncaughtExceptionHandler.uncaughtException(thread, panic)
	}

	/**
	 * Delivers a launch or new [intent] to every open Rust `Intents` stream, or queues it for the
	 * first stream opened.
	 *
	 * [GpuiActivity] calls this automatically. Custom Activities hosting a [GpuiView] should call it
	 * on the main thread in `onNewIntent`, and in `onCreate` only when `savedInstanceState == null`
	 * (recreated Activities and launches from Recents replay a prior intent; Recents intents are
	 * filtered out automatically).
	 */
	fun deliverIntent(intent: Intent) = SystemIntents.deliver(intent)

	/**
	 * Invokes the Rust method registered as [name] via `App::register_method` and returns its decoded
	 * JSON result (boolean, number, string, [JSONObject], `JSONArray`, or `null`).
	 *
	 * Does not require an Activity and starts the Rust app if needed, making it suitable for
	 * `WorkManager` workers, services, and broadcast receivers. Android may terminate the process
	 * once none of those components is running, so keep the component alive until this call returns.
	 * Cancelling the coroutine drops the Rust task handling the call.
	 *
	 * ```kotlin
	 * class SyncWorker(context: Context, parameters: WorkerParameters) : CoroutineWorker(context, parameters) {
	 *     override suspend fun doWork(): Result = try {
	 *         GpuiHost.callApp(applicationContext, "com.example.sync")
	 *         Result.success()
	 *     } catch (_: AppCallException) {
	 *         Result.retry()
	 *     }
	 * }
	 * ```
	 *
	 * Push handlers running on a background thread can bridge with `runBlocking`:
	 *
	 * ```kotlin
	 * class PushService : FirebaseMessagingService() {
	 *     override fun onMessageReceived(message: RemoteMessage) {
	 *         val data = JSONObject(message.data as Map<*, *>)
	 *         runBlocking { GpuiHost.callApp(applicationContext, "com.example.push", data) }
	 *     }
	 * }
	 * ```
	 *
	 * Safe to call from any thread, but never block the main thread waiting on it. Pass `null` for
	 * [arguments] when the Rust `AppMethod` is a unit struct.
	 *
	 * @throws AppCallException if [name] is unregistered, [arguments] fail to decode, or the method fails.
	 */
	suspend fun callApp(context: Context, name: String, arguments: JSONObject? = null): Any? = withContext(Dispatchers.Main) {
		GpuiView.load(context)
		start(context)
		Bridge.appCalls.call(name, arguments)
	}

	internal fun start(context: Context) {
		Fonts.readAssets(context.assets)
		SystemServices.start(context)
		if (watchingActivities) return
		watchingActivities = true
		(context.applicationContext as Application).registerActivityLifecycleCallbacks(lifecycle)
	}

	internal fun method(name: String) = methods[name]

	internal fun stream(name: String) = streams[name]

	internal fun shows(activity: Activity) {
		activities[activity] = activities.remove(activity) ?: ShownActivity()
		WindowControls.giveTo(activity)
	}

	internal fun destroyed(activity: Activity) {
		activities.remove(activity)?.work?.cancel()
	}

	internal fun started(activity: Activity) = activities[activity]?.started ?: true

	internal fun resumed(activity: Activity) = activities[activity]?.resumed ?: false
}

// Activities already resumed before the host registers lifecycle callbacks are treated as paused until next resumed.
private class ShownActivity {
	val work: Job = SupervisorJob()
	var started = true
	var resumed = false
}

/**
 * Error representing a Rust panic, delivered to [GpuiHost.onPanic].
 *
 * The message contains Rust's panic thread, source location, and payload. Each [StackTraceElement]
 * sets its class name to the shared library file name (for example, `libapp.so`) and its method name
 * to the hex call offset or, when symbols are present, the function name with file and line.
 */
class RustPanic(message: String, frames: String) : Error(message) {
	init {
		stackTrace = frames.lineSequence().filter(String::isNotEmpty).map { frame ->
			val (library, offset, function, file, line) = frame.split('\t')
			StackTraceElement(library, function.ifEmpty { offset }, file.ifEmpty { null }, line.toIntOrNull() ?: -1)
		}.toList().toTypedArray()
	}
}

/** Thrown by [GpuiHost.callApp] when the target method is unregistered, receives invalid arguments, or fails. */
class AppCallException(message: String) : Exception(message)

/** Thrown by [GpuiHost.withActivity] when no Activity is showing the app or it is destroyed mid-call. */
class NoActivityException : IllegalStateException("no Activity shows the app, or the one in use was destroyed")
