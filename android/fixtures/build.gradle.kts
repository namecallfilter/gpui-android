import com.android.build.api.variant.HostTestBuilder
import groovy.json.JsonSlurper
import io.github.namecallfilter.gpui.gradle.CargoNdk
import java.io.ByteArrayOutputStream
import javax.inject.Inject
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault

plugins {
	id("com.android.application")
	id("io.github.namecallfilter.gpui")
	// The hybrid example's native view is a Jetpack Compose view.
	id("org.jetbrains.kotlin.plugin.compose")
}

android {
	namespace = "io.github.namecallfilter.gpui.examples"
	// Compose 1.13 compiles against 37.1.
	compileSdk {
		version = release(37) { minorApiLevel = 1 }
	}

	defaultConfig {
		minSdk = 29
		targetSdk = 37
		versionCode = 1
		versionName = "0.0.0"
		testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
		// A test whose body does not end fails by name after this long. A test that waits longer says so
		// with `@Test(timeout = ...)`.
		testInstrumentationRunnerArguments["timeout_msec"] = "120000"
	}

	// Each example is an app of its own, whose library is the Cargo package in `fixtures/<example>`.
	// Android draws the theme's window background before an example's first frame, and its scrollbars
	// and, before Android 12, the glow at the end of a scroll in the theme's colors.
	// The window is drawn under the system bars, whose icons are the theme's until the app's first
	// batch gives them those of the system's mode. So an example whose root is white takes a light
	// theme with dark icons on the status bar, and `environment`, `gallery` and `scaffold`, whose
	// roots are light in light mode, one that is light, with dark icons, in light mode.
	val white = setOf("animation", "back", "background", "bars", "bridge", "canvas", "decoration", "drag", "effects", "elevation", "form", "fonts", "gestures", "icons", "images", "intents", "layout", "lifecycle", "locale", "measure", "morph", "navigation", "overflow", "overlay", "palette", "paragraphs", "presence", "primitives", "reflow", "ripple", "login", "shapes", "storage", "targets", "text", "transform", "values", "visibility", "hybrid", "webview")
	flavorDimensions += "example"
	productFlavors {
		for (example in listOf("hello", "counter", "queue", "touch", "scroll", "list", "lanes", "sections", "pager", "tasks", "chat", "feed", "text", "images", "icons", "layout", "focus", "decoration", "accessibility", "video", "measure", "visibility", "input", "back", "canvas", "lifecycle", "environment", "transform", "fields", "ripple", "palette", "transition", "values", "overlay", "bars", "reflow", "gallery", "presence", "animation", "shapes", "morph", "drag", "targets", "elevation", "overflow", "form", "fonts", "bridge", "primitives", "intents", "background", "locale", "gestures", "effects", "desktop", "storage", "login", "navigation", "paragraphs", "hybrid", "webview", "scaffold", "wasm")) {
			create(example) {
				applicationId = "io.github.namecallfilter.gpui.$example"
				manifestPlaceholders["label"] = example.replaceFirstChar(Char::uppercase)
				manifestPlaceholders["theme"] = when (example) {
					in white -> "@style/LightBars"
					"environment", "gallery", "scaffold" -> "@style/LightBarsByDay"
					else -> "@android:style/Theme.DeviceDefault.NoActionBar"
				}
			}
		}
	}

	buildFeatures {
		compose = true
	}

	buildTypes {
		release {
			isMinifyEnabled = true
			// Signed with the debug key so that the benchmarks can install it.
			signingConfig = signingConfigs.getByName("debug")
		}
	}

	// The tests run on Android 10 as well as the newest, so lint checks their calls to the platform against minSdk. It
	// checks nothing else, in any of the examples' sources, as the video example's own fails media3's opt-in check.
	lint {
		checkOnly += "NewApi"
		checkTestSources = true
	}
}

dependencies {
	implementation(project(":host"))
	androidTestImplementation("androidx.core:core:1.16.0")
	androidTestImplementation("androidx.recyclerview:recyclerview:1.4.0")
	androidTestImplementation("androidx.test:core:1.7.0")
	androidTestImplementation("androidx.test:runner:1.7.0")
	androidTestImplementation("androidx.test.ext:junit:1.3.0")
	androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
	"backgroundImplementation"("androidx.work:work-runtime:2.11.2")
	// The Credential Manager before Android 14.
	"loginImplementation"("androidx.credentials:credentials-play-services-auth:1.6.0")
	"videoImplementation"(project(":video"))
	"hybridImplementation"(platform("androidx.compose:compose-bom:2026.11.01"))
	"hybridImplementation"("androidx.compose.foundation:foundation")
	"webviewImplementation"(project(":webview"))
}

// Only the hybrid example has the Compose runtime, which the Compose compiler otherwise requires of every variant.
kotlin {
	compilerOptions {
		freeCompilerArgs.addAll("-P", "plugin:androidx.compose.compiler.plugins.kotlin:skipIrLoweringIfRuntimeNotFound=true")
	}
}

// AGP's `lint` runs on one variant, and each example's tests are in its own variant alone.
val lintDebug = tasks.register("lintDebug") {
	group = "verification"
	description = "Runs lint on every example's debug variant."
}

val compileDebugAndroidTestKotlin = tasks.register("compileDebugAndroidTestKotlin") {
	group = "verification"
	description = "Compiles every example's device tests."
}

androidComponents {
	// The examples have no unit tests, which lint would analyze all the same.
	beforeVariants { variant ->
		variant.hostTests.getValue(HostTestBuilder.UNIT_TEST_TYPE).enable = false
	}
	onVariants { variant ->
		val variantName = variant.name.replaceFirstChar(Char::uppercase)
		if (variant.buildType == "debug") {
			lintDebug.configure { dependsOn("lint$variantName") }
			compileDebugAndroidTestKotlin.configure { dependsOn("compile${variantName}AndroidTestKotlin") }
		}
		// The prefix keeps the packages and libraries apart from those of the apps in `examples/`, which build into the
		// same Cargo target directory.
		val fixture = "fixture_${variant.flavorName}"
		if (variant.flavorName == "wasm") {
			// The wasm example's library is gpui-android-wasm's, which runs the example built for wasm32 from its assets.
			variant.manifestPlaceholders.put("library", "gpui_android_wasm")
			tasks.named<CargoNdk>("cargo$variantName") { cargoPackage = "gpui-android-wasm" }
			val module = tasks.register<CargoWasm>("cargoWasm$variantName") {
				cargoPackage = fixture
				workingDir = layout.projectDirectory
			}
			variant.sources.assets?.addGeneratedSourceDirectory(module, CargoWasm::assets)
		} else {
			variant.manifestPlaceholders.put("library", fixture)
			tasks.named<CargoNdk>("cargo$variantName") { cargoPackage = fixture }
		}
	}
}

/** Builds a Cargo package's `cdylib` for `wasm32-unknown-unknown` into [assets], as `<package>.wasm`. */
@DisableCachingByDefault(because = "Cargo decides what is out of date")
abstract class CargoWasm : DefaultTask() {
	@get:Input
	abstract val cargoPackage: Property<String>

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
			commandLine("cargo", "build", "--package", cargoPackage.get(), "--target", "wasm32-unknown-unknown", "--release", "--message-format=json-render-diagnostics")
			standardOutput = messages
		}
		// Cargo names the files it built in the messages that it writes as JSON, one a line.
		val module = messages.toString().lineSequence()
			.filter { it.startsWith("{") }
			.map { JsonSlurper().parseText(it) as Map<*, *> }
			.filter { it["reason"] == "compiler-artifact" && (it["target"] as Map<*, *>)["name"] == cargoPackage.get() }
			.flatMap { it["filenames"] as List<*> }
			.map { File(it as String) }
			.single { it.extension == "wasm" }
		val asset = assets.get().asFile.apply { deleteRecursively() }.resolve(module.name)
		module.copyTo(asset)
	}
}
