package io.github.namecallfilter.gpui.examples

import android.app.Application
import io.github.namecallfilter.gpui.GpuiHost

class InputApp : Application() {
	override fun onCreate() {
		super.onCreate()
		GpuiHost.registerTextInputCustomizer("fixture.input.private_options") { input, arguments ->
			input.privateImeOptions = arguments.getString("options")
		}
	}
}
