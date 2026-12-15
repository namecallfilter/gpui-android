package io.github.namecallfilter.gpui.gradle

import com.android.build.api.dsl.ApplicationExtension
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import java.io.File
import java.lang.module.ModuleDescriptor
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.provider.Property
import org.gradle.kotlin.dsl.assign
import org.gradle.kotlin.dsl.create
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.register

/**
 * Gradle plugin (`io.github.namecallfilter.gpui`) that builds an Android app's Rust library with
 * `cargo ndk` and packages it into each variant's APK and App Bundle.
 *
 * Registers a `cargo<Variant>` task per Android application variant, using Cargo's dev profile for
 * debuggable variants and `--release` otherwise. Target ABIs default to `arm64-v8a,x86_64` and can
 * be overridden with `-Pabis=<abi1,abi2>` (for example, `-Pabis=x86_64` for an emulator).
 *
 * Cargo builds with the NDK that AGP strips the library with: the one that `android.ndkVersion` or
 * `android.ndkPath` names or, if the SDK does not have that version, the newest one that it has.
 * Stripped, a debug build's `RustPanic` has offsets in place of function names, which
 * `packaging.jniLibs.keepDebugSymbols` keeps.
 */
class GpuiPlugin : Plugin<Project> {
	override fun apply(project: Project) {
		val gpui = project.extensions.create<GpuiExtension>("gpui")
		project.pluginManager.withPlugin("com.android.application") {
			val components = project.extensions.getByType<ApplicationAndroidComponentsExtension>()
			components.finalizeDsl { android ->
				useInstalledNdk(project, android, components.sdkComponents.sdkDirectory.get().asFile.resolve("ndk"))
			}
			components.onVariants { variant ->
				val cargo = project.tasks.register<CargoNdk>("cargo${variant.name.replaceFirstChar(Char::uppercase)}") {
					cargoPackage.convention(gpui.cargoPackage)
					release = !variant.debuggable
					platform = variant.minSdk.apiLevel
					abis = project.providers.gradleProperty("abis").orElse("arm64-v8a,x86_64").map { it.split(',') }
					ndk = components.sdkComponents.ndkDirectory
					workingDir = project.layout.projectDirectory
				}
				variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoNdk::jniLibs)
			}
		}
	}

	// `ndkVersion` defaults to one exact version, and AGP packages libraries unstripped when the SDK does not have it.
	private fun useInstalledNdk(project: Project, android: ApplicationExtension, ndks: File) {
		if (android.ndkPath != null) return
		val installed = ndks.listFiles().orEmpty()
			.filter { it.name.matches(Regex("""\d+\.\d+\.\d+""")) && it.resolve("source.properties").isFile }
			.map { it.name }
		if (android.ndkVersion in installed) return
		val newest = installed.maxByOrNull(ModuleDescriptor.Version::parse) ?: return
		project.logger.lifecycle("NDK ${android.ndkVersion} is not installed, so ${project.path} is built with NDK $newest.")
		android.ndkVersion = newest
	}
}

/** Configuration extension registered under `gpui { ... }`. */
interface GpuiExtension {
	/**
	 * Cargo package name whose `cdylib` target is packaged as the app's native library.
	 *
	 * `cargo ndk` runs in the Android project directory, so the package must live there or in an
	 * enclosing Cargo workspace.
	 */
	val cargoPackage: Property<String>
}
