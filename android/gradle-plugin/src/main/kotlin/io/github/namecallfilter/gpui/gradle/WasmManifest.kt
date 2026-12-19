package io.github.namecallfilter.gpui.gradle

import org.gradle.api.DefaultTask
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.TaskAction
import org.gradle.work.DisableCachingByDefault

/**
 * Writes the manifest that runs an app in WASM mode: its library is the runtime's [library] in place
 * of the one that the app's own manifest names, and its module is the asset [module].
 */
@DisableCachingByDefault(because = "Writing the file takes less time than caching it")
internal abstract class WasmManifest : DefaultTask() {
	@get:Input
	abstract val library: Property<String>

	@get:Input
	abstract val module: Property<String>

	@get:OutputFile
	abstract val manifest: RegularFileProperty

	@TaskAction
	fun write() {
		manifest.get().asFile.writeText(
			"""
			<manifest xmlns:android="http://schemas.android.com/apk/res/android" xmlns:tools="http://schemas.android.com/tools">
				<application>
					<meta-data android:name="io.github.namecallfilter.gpui.library" android:value="${library.get()}" tools:replace="android:value" />
					<meta-data android:name="io.github.namecallfilter.gpui.wasm" android:value="${module.get()}" />
				</application>
			</manifest>
			""".trimIndent(),
		)
	}
}
