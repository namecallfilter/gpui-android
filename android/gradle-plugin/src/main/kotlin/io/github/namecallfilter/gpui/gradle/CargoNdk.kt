package io.github.namecallfilter.gpui.gradle

import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault

/** Runs `cargo ndk` to build a Cargo package's `cdylib` for each requested ABI into [jniLibs]. */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoNdk : DefaultTask() {
	@get:Input
	abstract val cargoPackage: Property<String>

	@get:Input
	abstract val release: Property<Boolean>

	// Matches the app's minSdk; the engine links against ATrace_* (API 23+).
	@get:Input
	abstract val platform: Property<Int>

	@get:Input
	abstract val abis: ListProperty<String>

	@get:Internal
	abstract val ndk: DirectoryProperty

	@get:Internal
	abstract val workingDir: DirectoryProperty

	@get:OutputDirectory
	abstract val jniLibs: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	init {
		outputs.upToDateWhen { false }
	}

	@TaskAction
	fun build() {
		val profile = if (release.get()) listOf("--release") else emptyList()
		// Clear stale .so files left over from builds with different ABI sets.
		jniLibs.get().asFile.deleteRecursively()
		exec.exec {
			workingDir = this@CargoNdk.workingDir.get().asFile
			environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
			commandLine(
				listOf(cargo(), "ndk", "--platform", platform.get().toString()) + abis.get().flatMap { listOf("-t", it) } + listOf("-o", jniLibs.get().asFile.path) +
					listOf("build", "-p", cargoPackage.get()) + profile,
			)
		}
	}
}

// The Cargo that `CARGO` names, as Cargo's own subcommands run it, or else the one on `PATH`.
internal fun cargo(): String = System.getenv("CARGO") ?: "cargo"
