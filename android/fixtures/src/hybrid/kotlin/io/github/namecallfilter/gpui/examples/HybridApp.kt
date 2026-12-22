package io.github.namecallfilter.gpui.examples

import android.app.Application
import android.content.Context
import android.view.ViewGroup
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.unit.dp
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiPlugin
import io.github.namecallfilter.gpui.GpuiView

class HybridApp : Application() {
	override fun onCreate() {
		super.onCreate()
		GpuiHost.registerPlugin(ComposeViews { Taps() })
		SheetViews.register()
		GpuiView.registerNativeView("late") {
			ComposeView(it).apply { setContent { if (late) BasicText(LATE, Modifier.padding(16.dp)) } }
		}
	}

	companion object {
		const val TAP = "Tap in Compose"
		const val LATE = "Compose came late"

		// Whether the Compose view that comes last in the list has its content.
		var late by mutableStateOf(false)

		fun tapped(taps: Int) = "Compose: tapped $taps times"
	}
}

// The manifest declares it as well, and it has no constructor that the host could make it with.
class ComposeViews(private val content: @Composable () -> Unit) : GpuiPlugin {
	override fun register(context: Context) {
		GpuiView.registerNativeView("compose") { ComposeView(it).apply { setContent(content) } }
	}
}

// Shows the window with no name above the two panes that its layout names.
class PanesActivity : GpuiActivity() {
	override fun setGpuiContentView(view: GpuiView) {
		setContentView(R.layout.panes)
		findViewById<ViewGroup>(R.id.first).addView(view)
	}
}

@Composable
private fun Taps() {
	var taps by remember { mutableIntStateOf(0) }
	Column(Modifier.background(Color(0xFFE8DEF8)).padding(16.dp)) {
		BasicText(HybridApp.tapped(taps))
		for (line in 1..taps) BasicText("Line $line")
		BasicText(HybridApp.TAP, Modifier.clickable { taps++ }.padding(vertical = 12.dp))
	}
}
