package io.github.namecallfilter.gpui.examples

import android.app.Application
import io.github.namecallfilter.gpui.GpuiHost
import kotlinx.coroutines.flow.flowOf

class WasmApp : Application() {
	override fun onCreate() {
		super.onCreate()
		// Each module that is loaded greets anew, so a greeting tells which one runs.
		GpuiHost.registerMethod("wasm.greet") { "Hello ${++greetings}" }
		GpuiHost.registerStream("wasm.ticks") { flowOf(1, 2, 3) }
	}

	companion object {
		var greetings = 0
	}
}
