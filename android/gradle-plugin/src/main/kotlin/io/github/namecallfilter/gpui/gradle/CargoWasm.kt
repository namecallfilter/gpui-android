package io.github.namecallfilter.gpui.gradle

import groovy.json.JsonSlurper
import java.io.ByteArrayOutputStream
import java.io.File
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.work.DisableCachingByDefault

/** Builds a Cargo package's `cdylib` for `wasm32-unknown-unknown` into [assets], as [module]. */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoWasm : CargoBuild() {
	@get:Input
	abstract val module: Property<String>

	@get:OutputDirectory
	abstract val assets: DirectoryProperty

	@TaskAction
	fun build() {
		val metadata = ByteArrayOutputStream()
		runCargo(listOf("metadata", "--no-deps", "--format-version", "1")) { standardOutput = metadata }
		val packages = (JsonSlurper().parseText(metadata.toString()) as Map<*, *>)["packages"] as List<*>
		val packageId = packages.map { it as Map<*, *> }.single { it["name"] == cargoPackage.get() }["id"]
		val messages = ByteArrayOutputStream()
		runCargo(buildArgs() + listOf("--lib", "--target", "wasm32-unknown-unknown", "--message-format=json-render-diagnostics")) {
			standardOutput = messages
		}
		// Cargo names the files it built in the messages that it writes as JSON, one a line. A dependency's library can
		// be a `cdylib` too.
		val built = messages.toString().lineSequence()
			.filter { it.startsWith("{") }
			.map { JsonSlurper().parseText(it) as Map<*, *> }
			.filter { it["reason"] == "compiler-artifact" && it["package_id"] == packageId }
			.flatMap { it["filenames"] as List<*> }
			.map { File(it as String) }
			.single { it.extension == "wasm" }
		built.copyTo(assets.get().asFile.apply { deleteRecursively() }.resolve(module.get()))
	}
}
