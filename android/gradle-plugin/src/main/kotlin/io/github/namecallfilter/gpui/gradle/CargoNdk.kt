package io.github.namecallfilter.gpui.gradle

import java.io.File
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.work.DisableCachingByDefault

/** Runs `cargo ndk` to build a Cargo package's `cdylib` for each requested ABI into [jniLibs]. */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoNdk : CargoBuild() {
	// Matches the app's minSdk; the engine links against ATrace_* (API 23+).
	@get:Input
	abstract val platform: Property<Int>

	@get:Input
	abstract val abis: ListProperty<String>

	@get:Internal
	abstract val ndk: DirectoryProperty

	@get:OutputDirectory
	abstract val jniLibs: DirectoryProperty

	@TaskAction
	fun build() {
		// Clear stale .so files left over from builds with different ABI sets.
		jniLibs.get().asFile.deleteRecursively()
		val ndkArgs = listOf("ndk", "--platform", platform.get().toString()) + abis.get().flatMap { listOf("-t", it) } + listOf("-o", jniLibs.get().asFile.path)
		val usesDefaultReleaseProfile = profile.get() == "release" && !hasReleaseProfile(workingDir.get().asFile)
		runCargo(ndkArgs + buildArgs()) {
			environment("ANDROID_NDK_HOME", ndk.get().asFile.path)
			// Cargo's env vars override Cargo.toml, so only supply release defaults when the project defines none.
			if (usesDefaultReleaseProfile) {
				val ignoreCase = File.separatorChar == '\\'
				for ((key, value) in DEFAULT_RELEASE_PROFILE) {
					if (environment.keys.none { it.equals(key, ignoreCase = ignoreCase) }) {
						environment(key, value)
					}
				}
			}
		}
	}

	internal companion object {
		val DEFAULT_RELEASE_PROFILE = mapOf(
			"CARGO_PROFILE_RELEASE_OPT_LEVEL" to "2",
			"CARGO_PROFILE_RELEASE_LTO" to "thin",
			"CARGO_PROFILE_RELEASE_CODEGEN_UNITS" to "1",
			"CARGO_PROFILE_RELEASE_PANIC" to "abort",
			"CARGO_PROFILE_RELEASE_STRIP" to "true",
		)
	}
}

private val WORKSPACE_SECTION = Regex("""^\s*\[\s*workspace\s*(?:\]|\.)""", RegexOption.MULTILINE)
private val TABLE_HEADER = Regex("""^\s*\[([^\[\]]+)\]\s*(?:#.*)?$""")
private val DOTTED_RELEASE_PROFILE = Regex("""^\s*profile\s*\.\s*release\s*(?:\.|=)""")
private val RELEASE_KEY = Regex("""^\s*release\s*(?:\.|=)""")

internal fun hasReleaseProfile(startDir: File): Boolean {
	var dir: File? = startDir.canonicalFile
	var nearestManifest: File? = null
	var workspaceManifest: File? = null
	while (dir != null) {
		val manifest = dir.resolve("Cargo.toml")
		if (manifest.isFile) {
			if (nearestManifest == null) nearestManifest = manifest
			if (workspaceManifest == null && WORKSPACE_SECTION.containsMatchIn(manifest.readText())) {
				workspaceManifest = manifest
			}
		}
		for (name in arrayOf("config.toml", "config")) {
			val config = dir.resolve(".cargo/$name")
			if (config.isFile && configuresReleaseProfile(config.readText())) return true
		}
		dir = dir.parentFile
	}
	val rootManifest = workspaceManifest ?: nearestManifest ?: return false
	return configuresReleaseProfile(rootManifest.readText())
}

internal fun configuresReleaseProfile(toml: String): Boolean {
	var section = ""
	for (line in toml.lineSequence()) {
		val trimmed = line.trimStart()
		if (trimmed.isEmpty() || trimmed.startsWith("#")) continue
		val header = TABLE_HEADER.matchEntire(trimmed)
		if (header != null) {
			section = header.groupValues[1].replace(Regex("""\s+"""), "")
			if (section == "profile.release") return true
			continue
		}
		if (section.isEmpty() && DOTTED_RELEASE_PROFILE.containsMatchIn(trimmed)) return true
		if (section == "profile" && RELEASE_KEY.containsMatchIn(trimmed)) return true
	}
	return false
}
