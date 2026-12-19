import com.android.build.api.dsl.ApplicationExtension

plugins {
	id("com.android.application") version "9.2.0" apply false
	// AGP compiles Kotlin with this Kotlin Gradle plugin, as Coil in the host's API needs a newer one than AGP's.
	id("org.jetbrains.kotlin.android") version "2.4.10" apply false
	id("io.github.namecallfilter.gpui") apply false
	id("org.jetbrains.kotlin.plugin.compose") version "2.4.10" apply false
}

// The two apps are built alike, so that they differ only in what draws their screens: the same content and window
// theme, R8 with the same rules and resource shrinking, a baseline profile of their own, and profileable from the shell
// in their manifests. `nonMinified` is the release build without R8, whose code keeps its names for
// `BaselineProfileGenerator` to record.
subprojects {
	pluginManager.withPlugin("com.android.application") {
		extensions.configure<ApplicationExtension> {
			// `-Pabis` picks the ABIs that the gpui plugin builds the Rust library for. Compose's dependencies have
			// native libraries too, so they keep only those ABIs', and both APKs hold the same ABIs.
			providers.gradleProperty("abis").orNull?.let { defaultConfig.ndk.abiFilters += it.split(',') }
			sourceSets.getByName("main") {
				assets.directories += rootDir.resolve("content/assets").path
				res.directories += rootDir.resolve("content/res").path
			}
			buildTypes {
				release {
					isMinifyEnabled = true
					isShrinkResources = true
					proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
					// Signed with the debug key so that the benchmarks can install it.
					signingConfig = signingConfigs.getByName("debug")
				}
				create("nonMinified") {
					initWith(getByName("release"))
					isMinifyEnabled = false
					isShrinkResources = false
					matchingFallbacks += "release"
				}
			}
		}
	}
}
