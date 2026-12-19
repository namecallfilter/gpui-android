package io.github.namecallfilter.gpui

import kotlinx.coroutines.CompletableDeferred

internal class SavedState {
	var kept: String? = null
		private set

	private var keptByApp = false
	private val restored = CompletableDeferred<String?>()

	fun keep(state: String?) {
		kept = state
		keptByApp = true
	}

	// Only the first Activity of the process can carry saved state from a killed prior process.
	fun restore(state: String?) {
		if (restored.complete(state) && !keptByApp) kept = state
	}

	suspend fun restored(): String? = restored.await()

	companion object {
		const val KEY = "io.github.namecallfilter.gpui.SAVED_STATE"
		val app = SavedState()

		fun registerMethods() {
			GpuiHost.registerBuiltInMethod("gpui.save_state") { app.keep(if (it.isNull("state")) null else it.getString("state")) }
			GpuiHost.registerBuiltInMethod("gpui.restored_state") { app.restored() }
		}
	}
}
