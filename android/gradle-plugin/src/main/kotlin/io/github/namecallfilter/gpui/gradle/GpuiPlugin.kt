package io.github.namecallfilter.gpui.gradle

import com.android.build.api.dsl.CommonExtension
import com.android.build.api.variant.AndroidComponentsExtension
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import com.android.build.api.variant.ApplicationVariant
import com.android.build.api.variant.DslExtension
import com.android.build.api.variant.LibraryAndroidComponentsExtension
import com.android.build.api.variant.Variant
import com.android.build.api.variant.VariantExtension
import java.lang.module.ModuleDescriptor
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.provider.Property
import org.gradle.api.provider.Provider
import org.gradle.kotlin.dsl.assign
import org.gradle.kotlin.dsl.create
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.register

/**
 * Gradle plugin (`io.github.namecallfilter.gpui`) that builds an Android app's or library's Rust
 * library with `cargo ndk` and packages it into each variant's APK, App Bundle or AAR.
 *
 * Registers a `cargo<Variant>` task per variant, using Cargo's dev profile for debuggable variants
 * and `--release` otherwise. When a project's Cargo workspace does not define `[profile.release]`
 * (and no enclosing `.cargo/config.toml` configures it), release builds default to `opt-level = 2`,
 * thin LTO, `codegen-units = 1`, `panic = "abort"`, and `strip = true` via `CARGO_PROFILE_RELEASE_*`
 * without overriding variables already set in the environment. Target ABIs default to
 * `arm64-v8a,x86_64` and can be overridden with `-Pabis=<abi1,abi2>` (for example, `-Pabis=x86_64`
 * for an emulator).
 *
 * An app's debuggable variants run in WASM mode if [GpuiExtension.wasm] says so: a
 * `cargoWasm<Variant>` task builds the Cargo package for `wasm32-unknown-unknown` with the release
 * profile into the variant's assets as `<package>.wasm`, the manifest names that module and, as the
 * app's library, `gpui_android_wasm`, and the variant depends on `io.github.namecallfilter.gpui:wasm`
 * of the plugin's version, which has that library. Its own library is not built. A build from a
 * checkout of gpui-android substitutes that dependency with the checkout's `:wasm` project.
 *
 * Cargo builds with the NDK that AGP strips the library with: the one that `android.ndkVersion` or
 * `android.ndkPath` names or, if the SDK does not have that version, the newest one that it has.
 * Stripped, a debug build's `RustPanic` has offsets in place of function names, which
 * `packaging.jniLibs.keepDebugSymbols` keeps.
 */
class GpuiPlugin : Plugin<Project> {
	override fun apply(project: Project) {
		val gpui = project.extensions.create<GpuiExtension>("gpui")
		gpui.wasm.convention(project.providers.gradleProperty("gpui.wasm").map(String::toBoolean).orElse(false))
		project.pluginManager.withPlugin("com.android.application") {
			val components = project.extensions.getByType<ApplicationAndroidComponentsExtension>()
			components.finalizeDsl { useInstalledNdk(project, it, components) }
			components.registerExtension(DslExtension.Builder("gpui").extendProductFlavorWith(GpuiExtension::class.java).build()) { config ->
				// The first flavor's setting is the first dimension's, which wins over those after it.
				val flavors = config.productFlavorsExtensions(GpuiExtension::class.java)
				GpuiVariant(
					cargoPackage = flavors.foldRight<GpuiExtension, Provider<String>>(gpui.cargoPackage) { flavor, others ->
						flavor.cargoPackage.orElse(others)
					},
					wasm = config.variant.debuggable && (flavors.firstNotNullOfOrNull { it.wasm.orNull } ?: gpui.wasm.get()),
				)
			}
			components.onVariants { variant ->
				val settings = checkNotNull(variant.getExtension(GpuiVariant::class.java))
				if (settings.wasm) {
					runInWasm(project, variant, settings.cargoPackage)
				} else {
					buildLibrary(project, components, variant, settings.cargoPackage)
				}
			}
		}
		project.pluginManager.withPlugin("com.android.library") {
			val components = project.extensions.getByType<LibraryAndroidComponentsExtension>()
			components.finalizeDsl { useInstalledNdk(project, it, components) }
			components.onVariants { buildLibrary(project, components, it, gpui.cargoPackage) }
		}
	}

	private fun buildLibrary(project: Project, components: AndroidComponentsExtension<*, *, *>, variant: Variant, cargoPackage: Provider<String>) {
		val cargo = project.tasks.register<CargoNdk>("cargo${variant.name.replaceFirstChar(Char::uppercase)}") {
			this.cargoPackage = cargoPackage
			release = !variant.debuggable
			platform = variant.minSdk.apiLevel
			abis = project.providers.gradleProperty("abis").orElse("arm64-v8a,x86_64").map { it.split(',') }
			ndk = components.sdkComponents.ndkDirectory
			workingDir = project.layout.projectDirectory
		}
		variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoNdk::jniLibs)
	}

	private fun runInWasm(project: Project, variant: ApplicationVariant, cargoPackage: Provider<String>) {
		val module = cargoPackage.map { "$it.wasm" }
		val cargo = project.tasks.register<CargoWasm>("cargoWasm${variant.name.replaceFirstChar(Char::uppercase)}") {
			this.cargoPackage = cargoPackage
			this.module = module
			workingDir = project.layout.projectDirectory
		}
		variant.sources.assets?.addGeneratedSourceDirectory(cargo, CargoWasm::assets)
		val manifest = project.tasks.register<WasmManifest>("wasmManifest${variant.name.replaceFirstChar(Char::uppercase)}") {
			this.module = module
		}
		variant.sources.manifests.addGeneratedManifestFile(manifest, WasmManifest::manifest)
		project.dependencies.add(variant.runtimeConfiguration.name, "io.github.namecallfilter.gpui:wasm:$version")
	}

	// `ndkVersion` defaults to one exact version, and AGP packages libraries unstripped when the SDK does not have it.
	private fun useInstalledNdk(project: Project, android: CommonExtension, components: AndroidComponentsExtension<*, *, *>) {
		if (android.ndkPath != null) return
		val ndks = components.sdkComponents.sdkDirectory.get().asFile.resolve("ndk")
		val installed = ndks.listFiles().orEmpty()
			.filter { it.name.matches(Regex("""\d+\.\d+\.\d+""")) && it.resolve("source.properties").isFile }
			.map { it.name }
		if (android.ndkVersion in installed) return
		val newest = installed.maxByOrNull(ModuleDescriptor.Version::parse) ?: return
		project.logger.lifecycle("NDK ${android.ndkVersion} is not installed, so ${project.path} is built with NDK $newest.")
		android.ndkVersion = newest
	}

	private companion object {
		// The version of `io.github.namecallfilter.gpui:wasm` that is released with the plugin.
		val version = checkNotNull(GpuiPlugin::class.java.getResource("version.txt")).readText().trim()
	}
}

/**
 * Configuration extension registered under `gpui { ... }`, which a product flavor of an app also
 * has, to give its own variants settings that take the place of the project's:
 *
 * ```kotlin
 * android {
 *     productFlavors {
 *         create("dev") {
 *             configure<GpuiExtension> { wasm = true }
 *         }
 *     }
 * }
 * ```
 *
 * In a flavor's block of a Kotlin build script, `gpui { ... }` is the project's.
 */
interface GpuiExtension {
	/**
	 * Cargo package name whose `cdylib` target is packaged as the app's native library.
	 *
	 * `cargo ndk` runs in the Android project directory, so the package must live there or in an
	 * enclosing Cargo workspace.
	 */
	val cargoPackage: Property<String>

	/**
	 * Whether the app's debuggable variants run in WASM mode, in which `gpui-android dev` loads each
	 * new build of the app into it while it runs. A variant that is not debuggable is built for
	 * Android all the same. Defaults to the Gradle property `gpui.wasm` (`-Pgpui.wasm=true`), and
	 * else to false.
	 */
	val wasm: Property<Boolean>
}

private class GpuiVariant(val cargoPackage: Provider<String>, val wasm: Boolean) : VariantExtension
