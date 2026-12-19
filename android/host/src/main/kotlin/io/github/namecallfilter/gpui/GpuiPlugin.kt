package io.github.namecallfilter.gpui

import android.content.Context
import android.os.Bundle

/**
 * Entry point for an Android plugin library to register native views ([GpuiView.registerNativeView]),
 * host methods ([GpuiHost.registerMethod]), and host streams ([GpuiHost.registerStream]).
 *
 * Declare the implementation class in the library manifest's `<application>` block:
 *
 * ```xml
 * <meta-data android:name="com.example.maps.MapsPlugin" android:value="io.github.namecallfilter.gpui.GpuiPlugin" />
 * ```
 *
 * [GpuiView.load] instantiates each declared plugin via its no-arg constructor and calls [register]
 * once per process on the main thread. An app gives [GpuiHost.registerPlugin] an instance of a
 * plugin that takes dependencies, which [GpuiView.load] then registers in place of its own.
 */
interface GpuiPlugin {
	/** Registers the plugin's native views, methods, and streams using the application [context]. */
	fun register(context: Context)
}

internal object Plugins {
	private val given = ArrayList<GpuiPlugin>()
	private var context: Context? = null

	fun add(plugin: GpuiPlugin) {
		val context = context
		if (context != null) plugin.register(context) else given += plugin
	}

	fun register(context: Context, metaData: Bundle) {
		if (this.context != null) return
		val app = context.applicationContext
		this.context = app
		for (key in metaData.keySet()) {
			// Meta-data values may be numbers or booleans, for which getString logs a warning.
			@Suppress("DEPRECATION")
			if (metaData.get(key) != GpuiPlugin::class.java.name) continue
			val type = Class.forName(key)
			if (given.none(type::isInstance)) (type.getDeclaredConstructor().newInstance() as GpuiPlugin).register(app)
		}
		given.forEach { it.register(app) }
		given.clear()
	}
}
