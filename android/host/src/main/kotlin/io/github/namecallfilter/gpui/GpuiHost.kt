package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.Application
import android.app.Notification
import android.app.PictureInPictureParams
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.RectF
import android.graphics.RenderEffect
import android.graphics.Typeface
import android.media.session.MediaSession
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.EditText
import androidx.activity.result.contract.ActivityResultContract
import androidx.annotation.RequiresApi
import androidx.recyclerview.widget.RecyclerView
import coil3.network.NetworkHeaders
import coil3.request.ImageRequest
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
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
 * stream namespaces are app-wide, so libraries should prefix their names; the `gpui.` prefix is the
 * host's, and registering one of its names replaces the host's own method or stream of that name.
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
	private val imageRequestInterceptors = CopyOnWriteArrayList<(ImageRequest.Builder, ImageRequestContext) -> Unit>()
	private val textInputCustomizers = ConcurrentHashMap<String, (EditText, JSONObject) -> Unit>()
	private val viewDecorators = ConcurrentHashMap<String, (View, JSONObject) -> Unit>()
	private val renderEffects = ConcurrentHashMap<String, (View, JSONObject) -> RenderEffect>()
	private val canvasCommands = ConcurrentHashMap<String, (Canvas, RectF, FloatArray, JSONObject) -> Unit>()

	// Ordered by most recently shown; accessed on the main thread only.
	private val activities = LinkedHashMap<Activity, ShownActivity>()

	private var watchingActivities = false

	// Single process-wide callback so detached GpuiViews are not retained until Activity destruction.
	private val lifecycle = object : Application.ActivityLifecycleCallbacks {
		// An Activity that shows the app in a Fragment, or in a layout it sets later, makes its GpuiView after this.
		override fun onActivityPostCreated(activity: Activity, savedInstanceState: Bundle?) {
			if (activity !in activities && savedInstanceState?.containsKey(SavedState.KEY) != true) return
			SavedState.app.restore(savedInstanceState?.getString(SavedState.KEY))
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
	 * Registers [interceptor] to change each request with which the host loads an image: one that an
	 * image element shows, one that Rust `App::prefetch_image` prefetches, and the artwork of the media
	 * session that Rust `App::set_media_session` sets. With it, an app adds the headers or the
	 * parameters that its image server wants, or changes where the image is loaded from.
	 *
	 * Invoked on the main thread, after the host has set up the request, in the order registered.
	 * [ImageRequestContext] has the headers and the options that the app gave the element. Headers that
	 * the interceptor sets replace those, so it adds to [ImageRequestContext.headers]. The request's
	 * listener and target are the host's: leave them as they are.
	 *
	 * ```kotlin
	 * GpuiHost.registerImageRequestInterceptor { request, context ->
	 *     val auth = context.options.optJSONObject("com.example.auth") ?: return@registerImageRequestInterceptor
	 *     val token = auth.getString("token")
	 *     request.httpHeaders(context.headers.newBuilder().set("Authorization", "Bearer $token").build())
	 * }
	 * ```
	 */
	fun registerImageRequestInterceptor(interceptor: (request: ImageRequest.Builder, context: ImageRequestContext) -> Unit) {
		imageRequestInterceptors += interceptor
	}

	/**
	 * Registers [control] as the handler for Rust `App::call_host` calls targeting `HostMethod` [name],
	 * for state that an Activity keeps, such as a window flag or the requested orientation.
	 *
	 * Each call applies [control] to the Activity showing the app, and the latest call's arguments are
	 * applied again to every Activity that shows the app after it, such as one recreated on a
	 * configuration change. A call while no Activity shows the app succeeds and applies to the next.
	 * Invoked on the main thread.
	 */
	fun registerActivityControl(name: String, control: (activity: Activity, arguments: JSONObject) -> Unit) =
		registerMethod(name, WindowControls.method(name, control))

	/**
	 * Registers [customizer] for the Rust text inputs whose `TextInput::customize` names [name], to set on
	 * an input's view what the input's own options do not say, such as its `TextClassifier` or private IME
	 * options, with the arguments that the input gives.
	 *
	 * Invoked on the main thread after the host applies the input's props, each time it applies any, so set
	 * each value every time it is invoked. Register it before the app shows an input that names it.
	 */
	fun registerTextInputCustomizer(name: String, customizer: (input: EditText, arguments: JSONObject) -> Unit) {
		textInputCustomizers[name] = customizer
	}

	internal fun textInputCustomizer(name: String) = checkNotNull(textInputCustomizers[name]) {
		"the app customizes a text input with \"$name\" and no customizer is registered as \"$name\": register one " +
			"with GpuiHost.registerTextInputCustomizer before the app shows the input"
	}

	/**
	 * Registers [decorator] for the Rust elements whose `HostViewElement::decorate` names [name], to set on an
	 * element's view what the element's own styles do not say, such as its `OutlineProvider` or a listener of its
	 * own, with the arguments that the element gives.
	 *
	 * Invoked on the main thread after the host applies the element's props, each time it applies any, so set
	 * each value every time it is invoked. A prop that moves through a transition or a bound value is set again
	 * on each of its frames, as are the view's background and `clipToOutline` when it is one of the element's box
	 * props, until the host next applies props. What it sets stays when the element no longer names it, and the
	 * host does not reuse the view for another element. Register it before the app shows an element that names it.
	 */
	fun registerViewDecorator(name: String, decorator: (view: View, arguments: JSONObject) -> Unit) {
		viewDecorators[name] = decorator
	}

	/**
	 * Registers [customizer] for the Rust lists whose `ListElement::customize` names [name], to set on a list's
	 * `RecyclerView` what the list's own props do not say, such as an `OnScrollListener` or an `ItemDecoration` of
	 * its own, with the arguments that the list gives. A list that snaps or is a pager has an `OnFlingListener` of
	 * its own.
	 *
	 * Invoked on the main thread after the host applies the list's props, each time it applies any, so set each
	 * value every time it is invoked. What the list's props set, such as its padding, layout manager, item animator,
	 * edge effects and snap helper, the host sets again when they change. Register it before the app shows a list
	 * that names it, under a name that no `HostViewElement::decorate` names.
	 */
	fun registerListCustomizer(name: String, customizer: (list: RecyclerView, arguments: JSONObject) -> Unit) =
		registerViewDecorator(name) { view, arguments ->
			check(view is RecyclerView) { "the app decorates a view that is not a list with the list customizer \"$name\"" }
			customizer(view, arguments)
		}

	internal fun viewDecorator(name: String) = checkNotNull(viewDecorators[name]) {
		"the app decorates a view with \"$name\" and no decorator is registered as \"$name\": register one " +
			"with GpuiHost.registerViewDecorator before the app shows the element"
	}

	/**
	 * Registers [effect] for the Rust elements whose `HostViewElement::render_effect` names [name], to make the
	 * `RenderEffect` that an element's view is drawn through, after the element's blur, from the view and the
	 * arguments that the element gives, such as one of a `RuntimeShader` that reads the view's size.
	 *
	 * Invoked on the main thread when the element names it or gives it other arguments and when the view's size
	 * changes. Register it before the app shows an element that names it.
	 */
	@RequiresApi(Build.VERSION_CODES.S)
	fun registerRenderEffect(name: String, effect: (view: View, arguments: JSONObject) -> RenderEffect) {
		renderEffects[name] = effect
	}

	internal fun renderEffect(name: String) = checkNotNull(renderEffects[name]) {
		"the app draws a view through \"$name\" and no render effect is registered as \"$name\": register one " +
			"with GpuiHost.registerRenderEffect before the app shows the element"
	}

	/**
	 * Registers [command] for the Rust canvases whose `HostCommandDrawing::paint_host_command` names [name], to
	 * draw on a canvas in [bounds][command], in dp, as the canvas is scaled so that a unit is a dp, with the
	 * numbers and the arguments that the canvas gives. What it does to the canvas's matrix and clip is undone
	 * after it.
	 *
	 * Invoked on the main thread each time the canvas draws, which can be each frame of an animation, so draw
	 * without allocating. Register it before the app draws a canvas that names it.
	 */
	fun registerCanvasCommand(
		name: String,
		command: (canvas: Canvas, bounds: RectF, numbers: FloatArray, arguments: JSONObject) -> Unit,
	) {
		canvasCommands[name] = command
	}

	internal fun canvasCommand(name: String) = checkNotNull(canvasCommands[name]) {
		"the app draws a canvas with \"$name\" and no canvas command is registered as \"$name\": register one " +
			"with GpuiHost.registerCanvasCommand before the app draws the canvas"
	}

	/**
	 * Registers [plugin] in place of the instance that [GpuiView.load] would make of its class from the
	 * manifest, so that a plugin can take dependencies, such as those that Hilt or Koin inject.
	 *
	 * Call on the main thread before [GpuiView.load] (for example, in `Application.onCreate`), which
	 * calls [GpuiPlugin.register]; after it, [plugin] registers at once.
	 */
	fun registerPlugin(plugin: GpuiPlugin) = Plugins.add(plugin)

	/**
	 * Registers [typeface] as the font family [name], in the place of the system family, the app's
	 * bundled fonts and the fonts that Rust `App::add_fonts` added of that name, until fonts of that
	 * name are added again. A text of another weight or slant is drawn in [typeface] at that weight and
	 * slant, as [Typeface.create] makes it, such as one from a downloadable font or a font resource.
	 *
	 * Call from any thread; a call on another thread takes effect on the main thread. Text already
	 * shown in the family is drawn again in [typeface].
	 */
	fun registerFontFamily(name: String, typeface: Typeface) = onMainThread {
		Fonts.register(name, typeface)
		GpuiView.fontsAdded(setOf(name))
	}

	/**
	 * Registers the fonts in [file], a TrueType or OpenType font or a collection of them, such as one
	 * that the app downloaded, as the fonts in its `assets/fonts` are: each for the family that its name
	 * table names, in the place of the fonts of that family before it.
	 *
	 * Call from any thread. The names are read on the calling thread, and the fonts take effect on the
	 * main thread. Text already shown in a family of the file is drawn again in its fonts.
	 *
	 * @throws IllegalArgumentException if [file] is not a font that the host can read.
	 */
	fun registerFontFile(file: File) {
		val fonts = Fonts.read(file)
		onMainThread {
			Fonts.add(fonts)
			GpuiView.fontsAdded(fonts.mapTo(HashSet()) { it.first.family })
		}
	}

	private fun onMainThread(action: () -> Unit) {
		if (Looper.myLooper() == Looper.getMainLooper()) action() else Handler(Looper.getMainLooper()).post(action)
	}

	/**
	 * Starts the Activity that [contract] makes of [input] from the Activity showing the app and returns
	 * the result that [contract] parses, as an `ActivityResultLauncher` does, from any `Activity` subclass.
	 *
	 * Takes the contracts of `ActivityResultContracts`, including those that request permissions or
	 * start an `IntentSender`. Keeps waiting while the Activity is recreated, such as on a configuration
	 * change; cancelling the coroutine stops waiting but leaves the started Activity open.
	 *
	 * @throws NoActivityException if no Activity shows the app, or it finishes before the result.
	 * @throws android.content.ActivityNotFoundException if no Activity handles the contract's intent.
	 */
	suspend fun <I, O> launchForResult(contract: ActivityResultContract<I, O>, input: I): O =
		withContext(Dispatchers.Main.immediate) { ResultFragment.await(contract, input) }

	// The host's own methods and streams leave in place what the app registered under their names first.
	internal fun registerBuiltInMethod(name: String, method: suspend (JSONObject) -> Any?) {
		methods.putIfAbsent(name, method)
	}

	internal fun registerBuiltInStream(name: String, stream: (JSONObject) -> Flow<Any?>) {
		streams.putIfAbsent(name, stream)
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
	 * Called with the builder of each notification that Rust `PostNotification` posts, its [id] and
	 * its [channel], after the host sets the icon, title, text, style and tap action and before it
	 * builds the notification. Add what the request does not carry, such as actions, a large icon, a
	 * color or a group. Invoked on the main thread; set it there too, for example in
	 * `Application.onCreate`.
	 */
	var customizeNotification: (builder: Notification.Builder, id: Int, channel: String) -> Unit = { _, _, _ -> }

	/**
	 * Called with the parameters of each picture-in-picture window that Rust
	 * `EnterPictureInPicture` or `SetPictureInPictureOnLeave` asks for and the Activity it is for,
	 * after the host sets the aspect ratio and source rect hint. Add what the request does not carry,
	 * such as remote actions or a title. For `SetPictureInPictureOnLeave`, the host then sets whether
	 * the Activity enters picture-in-picture as the user leaves it. Invoked on the main thread; set it
	 * there too.
	 */
	var customizePictureInPicture: (params: PictureInPictureParams.Builder, activity: Activity) -> Unit = { _, _ -> }

	/**
	 * Called with each media session that Rust `App::set_media_session` starts, after the host sets
	 * its callback and before it sets the metadata and playback state, which the host keeps setting
	 * on each update. Set what the app's session does not carry, such as the Activity that opens as
	 * the user taps it (`setSessionActivity`) or its extras. Invoked on the main thread; set it there
	 * too.
	 */
	var customizeMediaSession: (session: MediaSession) -> Unit = {}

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
		Bridge.appCalls.call(name, arguments)
	}

	/**
	 * Loads [module], a build of the app for `wasm32-unknown-unknown`, in place of the module that
	 * runs in WASM mode, as the app does with each build that `gpui-android dev` writes. The views are
	 * attached again to the new module's app, which is restored with the state that the app before it
	 * kept.
	 *
	 * @throws AppCallException if the app is not in WASM mode, or [module] cannot be read, is not a
	 *   module that the app's WASM library runs, or traps as it starts. The module that ran goes on
	 *   but in the last case.
	 */
	suspend fun loadWasmModule(context: Context, module: File) {
		withContext(Dispatchers.Main) {
			GpuiView.load(context)
			start(context)
			WasmModules.load(module)
		}.await()
	}

	internal fun start(context: Context) {
		Fonts.readAssets(context.assets)
		SystemServices.start(context)
		if (watchingActivities) return
		watchingActivities = true
		(context.applicationContext as Application).registerActivityLifecycleCallbacks(lifecycle)
	}

	internal fun interceptImageRequest(request: ImageRequest.Builder, context: ImageRequestContext) {
		for (interceptor in imageRequestInterceptors) interceptor(request, context)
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

/**
 * What the host knows of an image that it loads, which an interceptor that
 * [GpuiHost.registerImageRequestInterceptor] registers is given with the request. The headers and
 * the options are empty for an image that the app prefetches and for media artwork.
 *
 * @property uri The URI that the image is loaded from.
 * @property headers The HTTP headers that the app gave the image element with Rust's `headers`, which
 *   the request has.
 * @property options What the app gave the image element with Rust's `request_options`, each value
 *   as JSON by its tag.
 */
class ImageRequestContext internal constructor(val uri: String, val headers: NetworkHeaders, val options: JSONObject)

/** Thrown by [GpuiHost.callApp] when the target method is unregistered, receives invalid arguments, or fails. */
class AppCallException(message: String) : Exception(message)

/** Thrown by [GpuiHost.withActivity] when no Activity is showing the app or it is destroyed mid-call. */
class NoActivityException : IllegalStateException("no Activity shows the app, or the one in use was destroyed")
