package io.github.namecallfilter.gpui.examples

import android.content.Context
import android.view.MotionEvent
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.widget.NestedScrollView
import io.github.namecallfilter.gpui.GpuiView
import io.github.namecallfilter.gpui.NativeViewFactory
import org.json.JSONObject

// The native views of the window called "sheet", which count how many of them the host has disposed of.
object SheetViews {
	var disposed = 0
		private set

	fun register() {
		GpuiView.registerNativeView("lines", Lines)
		GpuiView.registerNativeView("strokes", Strokes)
	}

	private object Lines : NativeViewFactory<LinesView> {
		override fun create(context: Context) = LinesView(context, 0)

		override fun create(context: Context, arguments: JSONObject) = LinesView(context, arguments.getInt("lines"))

		override fun update(view: LinesView, arguments: JSONObject) = Unit

		override fun dispose(view: LinesView) {
			disposed++
		}
	}

	private object Strokes : NativeViewFactory<StrokesView> {
		override val keepsTouches = true

		override fun create(context: Context) = StrokesView(context)

		override fun update(view: StrokesView, arguments: JSONObject) = Unit

		override fun dispose(view: StrokesView) {
			disposed++
		}
	}
}

class LinesView(context: Context, val lines: Int) : NestedScrollView(context) {
	init {
		val column = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
		for (line in 1..lines) column.addView(TextView(context).apply { text = "Line $line" })
		addView(column)
	}
}

// Takes every touch that starts on it, as a canvas that draws strokes does.
class StrokesView(context: Context) : View(context) {
	var lastAction = -1
		private set

	override fun onTouchEvent(event: MotionEvent): Boolean {
		lastAction = event.actionMasked
		return true
	}
}
