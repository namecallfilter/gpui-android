package io.github.namecallfilter.gpui.gradle

import com.android.build.api.dsl.CommonExtension
import com.android.build.api.variant.AndroidComponentsExtension
import com.android.build.api.variant.ApplicationVariant
import com.android.build.api.variant.DslExtension
import com.android.build.api.variant.Variant
import com.android.build.api.variant.VariantExtension
import java.lang.module.ModuleDescriptor
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.model.ObjectFactory
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.MapProperty
import org.gradle.api.provider.Property
import org.gradle.api.provider.Provider
import org.gradle.kotlin.dsl.assign
import org.gradle.kotlin.dsl.create
import org.gradle.kotlin.dsl.listProperty
import org.gradle.kotlin.dsl.mapProperty
import org.gradle.kotlin.dsl.register

/**
 * Gradle plugin (`io.github.namecallfilter.gpui`) that builds an Android app's or library's Rust
 * library with `cargo ndk` and packages it into each variant's APK, App Bundle or AAR.
 *
 * The project applies the Android Gradle plugin of its own version, 9.2 or later, next to this one,
 * and an app that compiles Kotlin against the host needs the Kotlin Gradle plugin 2.4.10 or later
 * on its build classpath.
 *
 * Registers a `cargo<Variant>` task per variant, which builds with the variant's
 * [GpuiExtension.profile], by default Cargo's dev profile for debuggable variants and its release
 * profile otherwise. When a project's Cargo workspace does not define `[profile.release]` (and no
 * enclosing `.cargo/config.toml` configures it), release builds default to `opt-level = 2`, thin LTO,
 * `codegen-units = 1`, `panic = "abort"`, and `strip = true` via `CARGO_PROFILE_RELEASE_*` without
 * overriding variables already set in the environment. Target ABIs are [GpuiExtension.abis], and
 * `-Pabis=<abi1,abi2>` overrides them for a build (for example, `-Pabis=x86_64` for an emulator).
 *
 * An app's debuggable variants run in WASM mode if [GpuiExtension.wasm] says so: a
 * `cargoWasm<Variant>` task builds the Cargo package for `wasm32-unknown-unknown` with
 * [GpuiExtension.wasmProfile] into the variant's assets as `<package>.wasm`, the manifest names that
 * module and, as the app's library, [GpuiExtension.wasmRuntimeLibrary], and the variant depends on
 * [GpuiExtension.wasmRuntimeDependency], which has that library. Its own library is not built. A
 * build from a checkout of gpui-android substitutes that dependency with the checkout's `:wasm`
 * project.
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
		gpui.workingDir.convention(project.layout.projectDirectory)
		gpui.noDefaultFeatures.convention(false)
		// Interpreted, a debug build of the engine takes seconds to render a screen.
		gpui.wasmProfile.convention("release")
		gpui.wasmRuntimeLibrary.convention("gpui_android_wasm")
		gpui.wasmRuntimeDependency.convention("io.github.namecallfilter.gpui:wasm:$version")
		for (android in listOf("com.android.application", "com.android.library")) {
			project.pluginManager.withPlugin(android) {
				register(project, gpui, project.extensions.getByType(AndroidComponentsExtension::class.java))
			}
		}
	}

	private fun register(project: Project, gpui: GpuiExtension, components: AndroidComponentsExtension<*, *, *>) {
		components.finalizeDsl { useInstalledNdk(project, it as CommonExtension, components) }
		val dsl = DslExtension.Builder("gpui")
			.extendBuildTypeWith(GpuiExtension::class.java)
			.extendProductFlavorWith(GpuiExtension::class.java)
			.build()
		components.registerExtension(dsl) { config ->
			val buildType = config.buildTypeExtension(GpuiExtension::class.java)
			val flavors = config.productFlavorsExtensions(GpuiExtension::class.java)
			GpuiVariant(project.objects, config.variant.debuggable, listOf(buildType) + flavors + gpui)
		}
		components.onVariants { variant ->
			val settings = checkNotNull(variant.getExtension(GpuiVariant::class.java))
			if (variant is ApplicationVariant && variant.debuggable && settings.wasm.get()) {
				runInWasm(project, variant, settings)
			} else {
				buildLibrary(project, components, variant, settings)
			}
		}
	}

	private fun buildLibrary(project: Project, components: AndroidComponentsExtension<*, *, *>, variant: Variant, settings: GpuiVariant) {
		val cargo = project.tasks.register<CargoNdk>("cargo${variant.name.replaceFirstChar(Char::uppercase)}") {
			settings.configure(this)
			profile = settings.profile
			platform = variant.minSdk.apiLevel
			abis = project.providers.gradleProperty("abis").map { it.split(',') }.orElse(settings.abis)
			ndk = components.sdkComponents.ndkDirectory
		}
		variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoNdk::jniLibs)
	}

	private fun runInWasm(project: Project, variant: ApplicationVariant, settings: GpuiVariant) {
		val module = settings.cargoPackage.map { "$it.wasm" }
		val cargo = project.tasks.register<CargoWasm>("cargoWasm${variant.name.replaceFirstChar(Char::uppercase)}") {
			settings.configure(this)
			profile = settings.wasmProfile
			this.module = module
		}
		variant.sources.assets?.addGeneratedSourceDirectory(cargo, CargoWasm::assets)
		val manifest = project.tasks.register<WasmManifest>("wasmManifest${variant.name.replaceFirstChar(Char::uppercase)}") {
			library = settings.wasmRuntimeLibrary
			this.module = module
		}
		variant.sources.manifests.addGeneratedManifestFile(manifest, WasmManifest::manifest)
		project.dependencies.add(variant.runtimeConfiguration.name, settings.wasmRuntimeDependency.get())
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
 * Configuration extension registered under `gpui { ... }`, which a build type and a product flavor
 * also have, to give their own variants settings that take the place of the project's:
 *
 * ```kotlin
 * android {
 *     buildTypes {
 *         release {
 *             configure<GpuiExtension> { profile = "dist" }
 *         }
 *     }
 *     productFlavors {
 *         create("dev") {
 *             configure<GpuiExtension> { wasm = true }
 *         }
 *     }
 * }
 * ```
 *
 * A variant takes each setting from its build type, else from its flavors, the first dimension's
 * first, else from the project. Lists and maps add up: the project's, then the flavors', then the
 * build type's, which wins where two give a variable. In a build type's or flavor's block of a
 * Kotlin build script, `gpui { ... }` is the project's.
 */
interface GpuiExtension {
	/**
	 * Cargo package name whose `cdylib` target is packaged as the app's native library.
	 *
	 * Cargo runs in [workingDir], so the package must live there or in an enclosing Cargo workspace.
	 */
	val cargoPackage: Property<String>

	/**
	 * Whether the app's debuggable variants run in WASM mode, in which `gpui-android dev` loads each
	 * new build of the app into it while it runs. A variant that is not debuggable is built for
	 * Android all the same, as is a library. Defaults to the Gradle property `gpui.wasm`
	 * (`-Pgpui.wasm=true`), and else to false.
	 */
	val wasm: Property<Boolean>

	/** The directory that Cargo runs in. Defaults to the Android project's directory. */
	val workingDir: DirectoryProperty

	/** The ABIs that the library is built for. Defaults to `arm64-v8a` and `x86_64`. */
	val abis: ListProperty<String>

	/** The Cargo profile of the Android library. Defaults to `dev` for debuggable variants and `release` otherwise. */
	val profile: Property<String>

	/** The Cargo profile of the module in WASM mode. Defaults to `release`. */
	val wasmProfile: Property<String>

	/** The package's Cargo features to build with. */
	val features: ListProperty<String>

	/** Whether to build without the package's default features. Defaults to false. */
	val noDefaultFeatures: Property<Boolean>

	/** More arguments of `cargo build`, such as `--locked` or `--target-dir`. */
	val extraCargoArgs: ListProperty<String>

	/** Environment variables that Cargo runs with, such as `RUSTFLAGS`. */
	val environment: MapProperty<String, String>

	/** The library of [wasmRuntimeDependency] that runs the module. Defaults to `gpui_android_wasm`. */
	val wasmRuntimeLibrary: Property<String>

	/**
	 * The dependency that runs an app in WASM mode. Defaults to `io.github.namecallfilter.gpui:wasm`
	 * of the plugin's version.
	 */
	val wasmRuntimeDependency: Property<String>
}

// A variant's settings, of its build type, then its flavors and then the project, as `GpuiExtension` says.
private class GpuiVariant(private val objects: ObjectFactory, debuggable: Boolean, private val levels: List<GpuiExtension>) : VariantExtension {
	private fun <T : Any> pick(setting: (GpuiExtension) -> Provider<T>): Provider<T> = levels.map(setting).reduceRight { level, others -> level.orElse(others) }

	private fun all(setting: (GpuiExtension) -> ListProperty<String>): ListProperty<String> =
		objects.listProperty<String>().apply { levels.asReversed().forEach { addAll(setting(it)) } }

	val cargoPackage = pick { it.cargoPackage }
	val wasm = pick { it.wasm }
	val profile = pick { it.profile }.orElse(if (debuggable) "dev" else "release")
	val wasmProfile = pick { it.wasmProfile }
	val abis = all { it.abis }.map { it.distinct().ifEmpty { listOf("arm64-v8a", "x86_64") } }
	val wasmRuntimeLibrary = pick { it.wasmRuntimeLibrary }
	val wasmRuntimeDependency = pick { it.wasmRuntimeDependency }
	private val workingDir = pick { it.workingDir }
	private val features = all { it.features }
	private val noDefaultFeatures = pick { it.noDefaultFeatures }
	private val extraCargoArgs = all { it.extraCargoArgs }
	private val environment = objects.mapProperty<String, String>().apply { levels.asReversed().forEach { putAll(it.environment) } }

	fun configure(task: CargoBuild) {
		task.cargoPackage = cargoPackage
		task.workingDir = workingDir
		task.features = features
		task.noDefaultFeatures = noDefaultFeatures
		task.extraCargoArgs = extraCargoArgs
		task.environment = environment
	}
}
