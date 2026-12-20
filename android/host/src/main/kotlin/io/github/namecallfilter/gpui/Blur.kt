package io.github.namecallfilter.gpui

import android.graphics.RenderEffect
import android.graphics.Shader
import android.os.Build
import android.view.View
import androidx.annotation.RequiresApi
import kotlin.math.max
import org.json.JSONObject

// Skia converts blur radius to sigma via sigma = 0.57735 * radius + 0.5; invert that here.
internal fun blurRadius(deviation: Float): Float = max(deviation - 0.5f, 0f) / 0.57735f

internal fun showRenderEffect(view: View) {
	if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
	val box = view.background as? Box
	val radius = blurRadius(box?.blur ?: 0f)
	val blur = if (box != null && radius > 0f) RenderEffect.createBlurEffect(radius, radius, tileMode(box.blurTileMode)) else null
	val effect = (view.getTag(R.id.gpui_render_effect) as HostRenderEffect?)?.made
	view.setRenderEffect(if (blur == null || effect == null) blur ?: effect else RenderEffect.createChainEffect(effect, blur))
}

// `value` is the RenderEffect prop: the JSON of the registered effect's name and arguments, or nothing.
@RequiresApi(Build.VERSION_CODES.S)
internal fun hostRenderEffect(view: View, value: String) {
	(view.getTag(R.id.gpui_render_effect) as HostRenderEffect?)?.let(view::removeOnLayoutChangeListener)
	val effect = if (value.isEmpty()) {
		null
	} else {
		val json = JSONObject(value)
		HostRenderEffect(GpuiHost.renderEffect(json.getString("name")), json.getJSONObject("arguments"), view)
	}
	view.setTag(R.id.gpui_render_effect, effect)
	effect?.let(view::addOnLayoutChangeListener)
	showRenderEffect(view)
}

@RequiresApi(Build.VERSION_CODES.S)
private class HostRenderEffect(
	private val make: (View, JSONObject) -> RenderEffect,
	private val arguments: JSONObject,
	view: View,
) : View.OnLayoutChangeListener {
	var made = make(view, arguments)
		private set

	override fun onLayoutChange(
		view: View,
		left: Int,
		top: Int,
		right: Int,
		bottom: Int,
		oldLeft: Int,
		oldTop: Int,
		oldRight: Int,
		oldBottom: Int,
	) {
		if (right - left == oldRight - oldLeft && bottom - top == oldBottom - oldTop) return
		made = make(view, arguments)
		showRenderEffect(view)
	}
}

@RequiresApi(Build.VERSION_CODES.S)
private fun tileMode(mode: Int): Shader.TileMode = when (mode) {
	Wire.TileMode.CLAMP -> Shader.TileMode.CLAMP
	Wire.TileMode.REPEAT -> Shader.TileMode.REPEAT
	Wire.TileMode.MIRROR -> Shader.TileMode.MIRROR
	else -> Shader.TileMode.DECAL
}
