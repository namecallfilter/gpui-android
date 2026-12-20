package io.github.namecallfilter.gpui.examples

import android.app.Application
import android.graphics.Color
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.RenderEffect
import android.os.Build
import android.view.View
import android.view.ViewOutlineProvider
import io.github.namecallfilter.gpui.GpuiHost
import kotlin.math.min

class EffectsApp : Application() {
	override fun onCreate() {
		super.onCreate()
		GpuiHost.registerViewDecorator("fixture.effects.oval") { view, arguments ->
			val inset = (arguments.getInt("inset") * view.resources.displayMetrics.density).toInt()
			view.outlineProvider = object : ViewOutlineProvider() {
				override fun getOutline(view: View, outline: Outline) = outline.setOval(inset, 0, view.width - inset, view.height)
			}
			view.clipToOutline = true
		}
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
			GpuiHost.registerRenderEffect("fixture.effects.shift") { view, arguments ->
				RenderEffect.createOffsetEffect(view.width * arguments.getDouble("fraction").toFloat(), 0f)
			}
			GpuiHost.registerRenderEffect("fixture.effects.tint") { _, arguments ->
				val color = Color.parseColor(arguments.getString("color"))
				RenderEffect.createColorFilterEffect(PorterDuffColorFilter(color, PorterDuff.Mode.SRC_ATOP))
			}
		}
		val disc = Paint(Paint.ANTI_ALIAS_FLAG)
		GpuiHost.registerCanvasCommand("fixture.effects.disc") { canvas, bounds, numbers, arguments ->
			disc.color = Color.parseColor(arguments.getString("color"))
			canvas.drawCircle(bounds.centerX(), bounds.centerY(), min(numbers[0], min(bounds.width(), bounds.height()) / 2), disc)
		}
	}
}
