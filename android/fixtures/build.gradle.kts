import com.android.build.api.variant.HostTestBuilder
import io.github.namecallfilter.gpui.gradle.GpuiExtension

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
	val white = setOf("animation", "back", "blocks", "background", "bars", "board", "bridge", "canvas", "decoration", "drag", "effects", "elevation", "form", "fonts", "gestures", "icons", "images", "intents", "layers", "layout", "letters", "lifecycle", "locale", "measure", "morph", "navigation", "overflow", "overlay", "palette", "paragraphs", "presence", "primitives", "reflow", "ripple", "login", "shapes", "storage", "targets", "text", "transform", "values", "visibility", "hybrid", "webview")
	flavorDimensions += "example"
	productFlavors {
		for (example in listOf("hello", "counter", "blocks", "board", "queue", "touch", "scroll", "reveal", "list", "lanes", "sections", "pager", "tasks", "chat", "feed", "follow", "viewport", "sheet", "text", "letters", "images", "icons", "layout", "focus", "decoration", "accessibility", "video", "measure", "visibility", "input", "back", "canvas", "lifecycle", "environment", "transform", "fields", "ripple", "palette", "transition", "values", "overlay", "bars", "reflow", "gallery", "presence", "animation", "shapes", "morph", "drag", "targets", "elevation", "overflow", "form", "fonts", "bridge", "primitives", "intents", "background", "locale", "gestures", "effects", "layers", "desktop", "storage", "login", "navigation", "paragraphs", "hybrid", "webview", "scaffold", "wasm")) {
			create(example) {
				applicationId = "io.github.namecallfilter.gpui.$example"
				manifestPlaceholders["label"] = example.replaceFirstChar(Char::uppercase)
				manifestPlaceholders["theme"] = when (example) {
					in white -> "@style/LightBars"
					"environment", "gallery", "scaffold" -> "@style/LightBarsByDay"
					else -> "@android:style/Theme.DeviceDefault.NoActionBar"
				}
				// The prefix keeps the packages and libraries apart from those of the apps in `examples/`, which build
				// into the same Cargo target directory.
				manifestPlaceholders["library"] = "fixture_$example"
				configure<GpuiExtension> {
					cargoPackage = "fixture_$example"
					wasm = example == "wasm"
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
	}
}

// The library that runs the wasm example is this checkout's.
configurations.configureEach {
	resolutionStrategy.dependencySubstitution {
		substitute(module("io.github.namecallfilter.gpui:wasm")).using(project(":wasm"))
	}
}
