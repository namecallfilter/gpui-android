package io.github.namecallfilter.gpui

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.core.app.ActivityCompat
import androidx.core.app.ShareCompat
import androidx.core.os.BundleCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.onSubscription
import org.json.JSONObject

// Matches intents.rs.
@OptIn(ExperimentalCoroutinesApi::class)
internal object SystemIntents {
	private const val GRANTED = "granted"

	// Replays launch intents emitted before the stream subscribes.
	private val intents = MutableSharedFlow<Map<String, Any?>>(replay = Int.MAX_VALUE)

	fun register() {
		GpuiHost.registerBuiltInStream("gpui.intents") { intents.onSubscription { intents.resetReplayCache() } }
		GpuiHost.registerBuiltInMethod("gpui.check_permissions") { permissionStatuses(it.strings("permissions")) }
		GpuiHost.registerBuiltInMethod("gpui.request_permissions") { requestPermissions(it.strings("permissions")) }
		GpuiHost.registerBuiltInMethod("gpui.pick_media") { pickMedia(it.getString("kind"), it.getLong("limit")) }
		GpuiHost.registerBuiltInMethod("gpui.pick_files") { pickFiles(it.strings("mime_types"), it.getBoolean("multiple")) }
		GpuiHost.registerBuiltInMethod("gpui.share") { share(it) }
	}

	fun deliver(intent: Intent) {
		if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
		val extras = unparceled(null) { intent.extras?.apply { keySet() } }
		intents.tryEmit(
			mapOf(
				"action" to intent.action,
				"data" to intent.dataString,
				"mime_type" to intent.type,
				"categories" to intent.categories.orEmpty().sorted(),
				"clip_uris" to clipUris(intent.clipData, extras),
				"extras" to extras?.let(::jsonExtras).orEmpty(),
			),
		)
		if (intents.subscriptionCount.value > 0) intents.resetReplayCache()
	}

	// An app can send a list of other Parcelables as EXTRA_STREAM, which the typed read does not check.
	private fun clipUris(clip: ClipData?, extras: Bundle?): List<String> {
		val clipped = if (clip == null) emptyList() else List(clip.itemCount) { clip.getItemAt(it).uri }
		val streams = if (extras == null) {
			emptyList()
		} else {
			unparceled(emptyList()) {
				BundleCompat.getParcelableArrayList(extras, Intent.EXTRA_STREAM, Uri::class.java)
					?: listOfNotNull(BundleCompat.getParcelable(extras, Intent.EXTRA_STREAM, Uri::class.java))
			}
		}
		return (clipped + streams).filterIsInstance<Uri>().map(Uri::toString).distinct()
	}

	@Suppress("DEPRECATION") // Bundle.get, which reads an extra of any type
	private fun jsonExtras(extras: Bundle): Map<String, Any> =
		extras.keySet().mapNotNull { key -> unparceled(null) { json(extras.get(key)) }?.let { key to it } }.toMap()

	// Any app can send an intent whose extras hold a Parcelable or Serializable that this one has no class for, which throws
	// once read: a BadParcelableException, or before Android 13 a bare RuntimeException for a Serializable.
	private inline fun <T> unparceled(otherwise: T, read: () -> T): T = try {
		read()
	} catch (_: RuntimeException) {
		otherwise
	}

	// Matches Intent.extras in intents.rs: null for a value that JSON cannot hold.
	private fun json(value: Any?): Any? = when (value) {
		null -> JSONObject.NULL
		is Boolean, is Int, is Long, is Short, is Byte, is String -> value
		is Float -> value.takeIf { it.isFinite() }
		is Double -> value.takeIf { it.isFinite() }
		is Char, is CharSequence -> value.toString()
		is BooleanArray -> jsonArray(value.asList())
		is ByteArray -> jsonArray(value.asList())
		is ShortArray -> jsonArray(value.asList())
		is CharArray -> jsonArray(value.asList())
		is IntArray -> jsonArray(value.asList())
		is LongArray -> jsonArray(value.asList())
		is FloatArray -> jsonArray(value.asList())
		is DoubleArray -> jsonArray(value.asList())
		is Array<*> -> jsonArray(value.asList())
		is List<*> -> jsonArray(value)
		else -> null
	}

	private fun jsonArray(values: List<*>): List<Any>? = values.map { json(it) ?: return null }

	private suspend fun permissionStatuses(permissions: List<String>): Map<String, String> = GpuiHost.withActivity { activity ->
		permissions.associateWith { permission ->
			when {
				ContextCompat.checkSelfPermission(activity, permission) == PackageManager.PERMISSION_GRANTED -> GRANTED
				ActivityCompat.shouldShowRequestPermissionRationale(activity, permission) -> "show_rationale"
				else -> "denied"
			}
		}
	}

	private suspend fun requestPermissions(permissions: List<String>): Map<String, String> {
		val statuses = permissionStatuses(permissions)
		// Android pauses the Activity even when requesting already-granted permissions.
		if (statuses.values.all { it == GRANTED }) return statuses
		ResultFragment.await(RequestMultiplePermissions(), permissions.toTypedArray())
		return permissionStatuses(permissions)
	}

	private suspend fun pickMedia(kind: String, limit: Long): List<String> {
		val request = PickVisualMediaRequest(
			when (kind) {
				"images" -> PickVisualMedia.ImageOnly
				"videos" -> PickVisualMedia.VideoOnly
				"images_and_videos" -> PickVisualMedia.ImageAndVideo
				else -> throw IllegalArgumentException("no kind of media is $kind")
			},
		)
		val most = limit.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
		val picked = if (most == 1) {
			listOfNotNull(ResultFragment.await(PickVisualMedia(), request))
		} else {
			ResultFragment.await(PickMultipleVisualMedia(most), request)
		}
		// The fallback document picker ignores the photo picker's selection limit.
		return picked.take(most).map(Uri::toString)
	}

	private suspend fun pickFiles(mimeTypes: List<String>, multiple: Boolean): List<String> {
		val contract = object : OpenMultipleDocuments() {
			override fun createIntent(context: Context, input: Array<String>) = super.createIntent(context, input)
				.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
				.addCategory(Intent.CATEGORY_OPENABLE)
		}
		return ResultFragment.await(contract, mimeTypes.ifEmpty { listOf("*/*") }.toTypedArray()).map(Uri::toString)
	}

	// Matches Share in intents.rs.
	private suspend fun share(arguments: JSONObject) = GpuiHost.withActivity { activity ->
		val uris = arguments.strings("uris")
		val share = ShareCompat.IntentBuilder(activity).setType(arguments.text("mime_type") ?: "text/plain")
		arguments.text("text")?.let(share::setText)
		arguments.text("subject")?.let(share::setSubject)
		uris.forEach { share.addStream(Uri.parse(it)) }
		arguments.text("title")?.let { share.intent.putExtra(Intent.EXTRA_TITLE, it) }
		share.startChooser()
	}

	private fun JSONObject.strings(name: String): List<String> = getJSONArray(name).let { array -> List(array.length(), array::getString) }

	private fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)
}
