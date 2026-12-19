package io.github.namecallfilter.gpui

import android.content.Context
import android.content.pm.ApplicationInfo
import android.os.Bundle
import android.os.FileObserver
import android.os.Handler
import android.os.Looper
import android.util.Log
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import org.json.JSONObject

/**
 * Runs the app as the WebAssembly module that the manifest names, which the library of the
 * `gpui-android-wasm` crate loads:
 *
 * ```xml
 * <meta-data android:name="io.github.namecallfilter.gpui.wasm" android:value="app.wasm" />
 * ```
 *
 * The module is the asset of that name. A debuggable app loads in its place `files/gpui/dev.wasm`
 * of its data directory, if that was written after the app was installed, and loads each module
 * that is written there while it runs, once the file is closed or moved there. The views are then
 * attached again, to the new module's app.
 */
internal object WasmModules {
	private const val MODULE = "io.github.namecallfilter.gpui.wasm"

	// The method of gpui-android-wasm's library that loads a module.
	private const val LOAD = "gpui.wasm.load"

	// Main thread only.
	private var started = false

	// A FileObserver that is collected stops watching.
	private var devModules: FileObserver? = null

	private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

	fun start(context: Context, metaData: Bundle) {
		val asset = metaData.getString(MODULE) ?: return
		if (started) return
		started = true
		val dev = File(context.filesDir, "gpui/dev.wasm")
		val debuggable = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
		val installed = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime
		load(if (debuggable && dev.lastModified() > installed) dev else copy(context, asset, installed))
		if (debuggable) devModules = watch(dev)
	}

	// The library reads the module from a file, and an asset is one only inside the APK. A copy made
	// since the app was installed is of the asset that the APK has.
	private fun copy(context: Context, asset: String, installed: Long): File {
		val module = File(context.codeCacheDir, "gpui/$asset")
		if (module.lastModified() > installed) return module
		checkNotNull(module.parentFile).mkdirs()
		val part = File("${module.path}.part")
		context.assets.open(asset).use { input -> part.outputStream().use { input.copyTo(it) } }
		check(part.renameTo(module)) { "$part could not be moved to $module" }
		return module
	}

	private fun watch(dev: File): FileObserver {
		val directory = checkNotNull(dev.parentFile).apply { mkdirs() }
		val mainThread = Handler(Looper.getMainLooper())
		return object : FileObserver(directory, CLOSE_WRITE or MOVED_TO) {
			override fun onEvent(event: Int, path: String?) {
				if (path == dev.name) mainThread.post { load(dev) }
			}
		}.apply { startWatching() }
	}

	/**
	 * Loads [module] in place of the module that runs, if any, and attaches the views again to its
	 * app. Main thread only. The call fails if the module was not loaded, which is logged.
	 */
	// Undispatched, the app is called before the coroutine suspends, and so before the views attach again.
	fun load(module: File): Deferred<Any?> = GpuiView.attachAllAgain {
		scope.async(start = CoroutineStart.UNDISPATCHED) {
			try {
				Bridge.appCalls.call(LOAD, JSONObject().put("path", module.path))
			} catch (exception: AppCallException) {
				Log.e("gpui", "the module ${module.path} was not loaded", exception)
				throw exception
			}
		}
	}
}
