package io.github.namecallfilter.gpui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Bundle
import android.os.PersistableBundle
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.core.view.ViewCompat
import coil3.SingletonImageLoader
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.size.Size
import java.io.FileNotFoundException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.withContext

// Built-in gpui.* host methods; content methods match content.rs.
internal object SystemServices {
	private const val METADATA = "io.github.namecallfilter.gpui.METADATA"

	// ClipDescription.EXTRA_IS_SENSITIVE from API 33, which Android's docs have apps set before it too, as keyboards read it.
	private const val IS_SENSITIVE = "android.content.extra.IS_SENSITIVE"

	private const val READ_AND_WRITE = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION

	// CustomTabsIntent.EXTRA_SESSION from androidx.browser (null binder = sessionless tab).
	private const val CUSTOM_TAB_SESSION = "android.support.customtabs.extra.SESSION"

	lateinit var context: Context
		private set

	fun start(context: Context) {
		if (::context.isInitialized) return
		val app = context.applicationContext
		this.context = app
		GpuiHost.registerBuiltInMethod("gpui.open_url") { open(view(it.getString("url"))) }
		GpuiHost.registerBuiltInMethod("gpui.open_custom_tab") {
			open(view(it.getString("url")).putExtras(Bundle().apply { putBinder(CUSTOM_TAB_SESSION, null) }))
		}
		GpuiHost.registerBuiltInMethod("gpui.perform_haptic_feedback") { arguments ->
			GpuiHost.withActivity { ViewCompat.performHapticFeedback(it.window.decorView, arguments.getInt("feedback")) }
			Unit
		}
		GpuiHost.registerBuiltInMethod("gpui.show_toast") {
			Toast.makeText(app, it.getString("text"), it.getInt("duration")).show()
		}
		GpuiHost.registerBuiltInMethod("gpui.prefetch_image") {
			val uri = it.getString("uri")
			val request = ImageRequest.Builder(app).data(uri).size(Size.ORIGINAL)
			(SingletonImageLoader.get(app).execute(RequestedImage.NONE.build(request, uri)) as? ErrorResult)?.let { error -> throw error.throwable }
		}
		GpuiHost.registerBuiltInMethod("gpui.query_content") { queryContent(Uri.parse(it.getString("uri"))) }
		GpuiHost.registerBuiltInMethod("gpui.keep_content_access") {
			app.contentResolver.takePersistableUriPermission(Uri.parse(it.getString("uri")), grants(it.getString("mode")))
		}
		GpuiHost.registerBuiltInMethod("gpui.release_content_access") {
			app.contentResolver.releasePersistableUriPermission(Uri.parse(it.getString("uri")), READ_AND_WRITE)
		}
		GpuiHost.registerBuiltInMethod("gpui.kept_content") {
			app.contentResolver.persistedUriPermissions.filter { it.isReadPermission || it.isWritePermission }.map { it.uri.toString() }
		}
		GpuiHost.registerBuiltInStream("gpui.memory_trims") { memoryTrims() }
		WindowControls.registerMethods()
		PictureInPicture.registerMethods()
		MediaSessions.registerMethods(app)
		SystemIntents.register()
		Notifications(app).registerMethods()
		Passkeys.registerMethods()
		Prompts.registerMethods()
		SavedState.registerMethods()
		Storage(app).registerMethods()
	}

	// Android matches URI schemes case-sensitively.
	private fun view(url: String) = Intent(Intent.ACTION_VIEW, Uri.parse(url).normalizeScheme())

	private suspend fun open(intent: Intent) = GpuiHost.withActivity { it.startActivity(intent) }

	// Matches ContentMode in content.rs.
	private fun grants(mode: String) = when (mode) {
		"read" -> Intent.FLAG_GRANT_READ_URI_PERMISSION
		"write" -> Intent.FLAG_GRANT_WRITE_URI_PERMISSION
		"read_write" -> READ_AND_WRITE
		else -> throw IllegalArgumentException("no content mode is $mode")
	}

	private suspend fun queryContent(uri: Uri): Map<String, Any?> = withContext(Dispatchers.IO) {
		val resolver = context.contentResolver
		val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
		val row = resolver.query(uri, columns, null, null, null)?.use { row ->
			if (!row.moveToFirst()) return@use emptyMap()
			mapOf(
				"name" to row.getString(0),
				"size" to if (row.isNull(1)) null else row.getLong(1),
			)
		}
		(row ?: emptyMap()) + ("mime_type" to resolver.getType(uri))
	}

	private fun memoryTrims() = callbackFlow {
		val callbacks = object : ComponentCallbacks2 {
			override fun onTrimMemory(level: Int) {
				trySend(memoryTrim(level))
			}

			override fun onConfigurationChanged(newConfig: Configuration) = Unit

			@Deprecated("onTrimMemory has taken its place since Android 4.")
			override fun onLowMemory() = Unit
		}
		context.registerComponentCallbacks(callbacks)
		awaitClose { context.unregisterComponentCallbacks(callbacks) }
	}

	// Android may introduce intermediate trim levels; map each to the threshold below it.
	@Suppress("DEPRECATION")
	private fun memoryTrim(level: Int) = when {
		level >= ComponentCallbacks2.TRIM_MEMORY_COMPLETE -> "complete"
		level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE -> "moderate"
		level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND -> "background"
		level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN -> "ui_hidden"
		level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL -> "running_critical"
		level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW -> "running_low"
		else -> "running_moderate"
	}

	// Thread-safe and blocking; caller owns the returned file descriptor.
	fun openContent(uri: String, mode: String): Int =
		context.contentResolver.openFileDescriptor(Uri.parse(uri), mode)?.detachFd() ?: throw FileNotFoundException("$uri has no provider")

	// Thread-safe; joins multi-item clips with '\n' to match Android text-field paste.
	fun readClipboard(): Array<String?>? {
		val clip = clipboard().primaryClip ?: return null
		val texts = (0 until clip.itemCount).mapNotNull { clip.getItemAt(it).text }
		if (texts.isEmpty()) return null
		return arrayOf(texts.joinToString("\n"), clip.description.extras?.getString(METADATA))
	}

	fun writeClipboard(text: String, metadata: String?, sensitive: Boolean) {
		val clip = ClipData.newPlainText(null, text)
		if (metadata != null || sensitive) {
			clip.description.extras = PersistableBundle().apply {
				if (metadata != null) putString(METADATA, metadata)
				if (sensitive) putBoolean(IS_SENSITIVE, true)
			}
		}
		clipboard().setPrimaryClip(clip)
	}

	// Thread-safe; unlike the clip, its description shows no "pasted from your clipboard" toast from Android 12 on.
	fun clipboardMimeTypes(): Array<String> {
		val description = clipboard().primaryClipDescription ?: return emptyArray()
		return Array(description.mimeTypeCount, description::getMimeType)
	}

	private fun clipboard() = context.getSystemService(ClipboardManager::class.java)
}
