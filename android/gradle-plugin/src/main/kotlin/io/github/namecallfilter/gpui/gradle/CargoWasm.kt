package io.github.namecallfilter.gpui.gradle

import groovy.json.JsonSlurper
import java.io.ByteArrayOutputStream
import java.io.File
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault

/**
 * Builds a Cargo package's `cdylib` for `wasm32-unknown-unknown` with the release profile into
 * [assets], as [module].
 */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoWasm : DefaultTask() {
	@get:Input
	abstract val cargoPackage: Property<String>

	@get:Input
	abstract val module: Property<String>

	@get:Internal
	abstract val workingDir: DirectoryProperty

	@get:OutputDirectory
	abstract val assets: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	init {
		outputs.upToDateWhen { false }
	}

	@TaskAction
	fun build() {
		val messages = ByteArrayOutputStream()
		// Interpreted, a debug build of the engine takes seconds to render a screen.
		exec.exec {
			workingDir = this@CargoWasm.workingDir.get().asFile
			commandLine(
				cargo(), "build", "--package", cargoPackage.get(), "--lib", "--target", "wasm32-unknown-unknown", "--release",
				"--message-format=json-render-diagnostics",
			)
			standardOutput = messages
		}
		// Cargo names the files it built in the messages that it writes as JSON, one a line.
		val library = cargoPackage.get().replace('-', '_')
		val built = messages.toString().lineSequence()
			.filter { it.startsWith("{") }
			.map { JsonSlurper().parseText(it) as Map<*, *> }
			.filter { it["reason"] == "compiler-artifact" && (it["target"] as Map<*, *>)["name"] == library }
			.flatMap { it["filenames"] as List<*> }
			.map { File(it as String) }
			.single { it.extension == "wasm" }
		built.copyTo(assets.get().asFile.apply { deleteRecursively() }.resolve(module.get()))
	}
}
