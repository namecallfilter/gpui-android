package io.github.namecallfilter.gpui.gradle

import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.MapProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.process.ExecOperations
import org.gradle.process.ExecSpec
import org.gradle.work.DisableCachingByDefault

/** Builds a Cargo package's library as a variant's [GpuiExtension] settings say. */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoBuild : DefaultTask() {
	@get:Input
	abstract val cargoPackage: Property<String>

	@get:Input
	abstract val profile: Property<String>

	@get:Input
	abstract val features: ListProperty<String>

	@get:Input
	abstract val noDefaultFeatures: Property<Boolean>

	@get:Input
	abstract val extraCargoArgs: ListProperty<String>

	@get:Input
	abstract val environment: MapProperty<String, String>

	@get:Internal
	abstract val workingDir: DirectoryProperty

	@get:Inject
	abstract val exec: ExecOperations

	init {
		outputs.upToDateWhen { false }
	}

	internal fun buildArgs(): List<String> = buildList {
		addAll(listOf("build", "--package", cargoPackage.get(), "--profile", profile.get()))
		if (features.get().isNotEmpty()) addAll(listOf("--features", features.get().joinToString(",")))
		if (noDefaultFeatures.get()) add("--no-default-features")
		addAll(extraCargoArgs.get())
	}

	internal fun runCargo(args: List<String>, configure: ExecSpec.() -> Unit = {}) {
		exec.exec {
			workingDir = this@CargoBuild.workingDir.get().asFile
			environment(this@CargoBuild.environment.get())
			commandLine(listOf(cargo()) + args)
			configure()
		}
	}
}

// The Cargo that `CARGO` names, as Cargo's own subcommands run it, or else the one on `PATH`.
private fun cargo(): String = System.getenv("CARGO") ?: "cargo"
