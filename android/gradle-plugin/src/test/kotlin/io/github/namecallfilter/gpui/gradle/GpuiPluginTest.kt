package io.github.namecallfilter.gpui.gradle

import java.io.File
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory
import org.gradle.testkit.runner.BuildResult
import org.gradle.testkit.runner.GradleRunner
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.ClassRule
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.w3c.dom.Element

class GpuiPluginTest {
	@get:Rule
	val project = TemporaryFolder()

	@Before
	fun writeApp() {
		project.newFile("settings.gradle.kts").writeText(
			"""
			dependencyResolutionManagement {
				repositories {
					google()
					mavenCentral()
				}
			}

			rootProject.name = "app"
			""".trimIndent(),
		)
		project.newFile("build.gradle.kts").writeText(
			"""
			plugins {
				id("com.android.application")
				id("io.github.namecallfilter.gpui")
			}

			android {
				namespace = "com.example.fixture"
				compileSdk = 37
				defaultConfig {
					minSdk = 29
					versionCode = 1
				}
				// The stand-in's libraries are no ELF files to strip.
				packaging.jniLibs.keepDebugSymbols += "**/*.so"
			}

			gpui {
				cargoPackage = "fixture-app"
			}
			""".trimIndent(),
		)
		project.newFolder("src", "main")
		project.newFile("src/main/AndroidManifest.xml").writeText("<manifest />")
	}

	@After
	fun forgetCargoRuns() {
		fakeCargo.resolveSibling("args.txt").delete()
		fakeCargo.resolveSibling("env.txt").delete()
	}

	@Test
	fun debugApkHasTheDevProfileLibraryOfEachAbiItIsBuiltFor() {
		build("assembleDebug", "-Pabis=x86_64")

		assertEquals(listOf("ndk --platform 29 -t x86_64 -o <out> build --package fixture-app --profile dev"), cargoRuns())
		assertEquals(listOf(""), cargoReleaseProfileEnvs())
		assertEquals(listOf("lib/x86_64/libfixture_app.so"), libraries("build/outputs/apk/debug/app-debug.apk"))
	}

	@Test
	fun releaseBundleHasTheReleaseProfileLibraryOfEachDefaultAbi() {
		build("bundleRelease")

		assertEquals(listOf("ndk --platform 29 -t arm64-v8a -t x86_64 -o <out> build --package fixture-app --profile release"), cargoRuns())
		assertEquals(listOf(DEFAULT_RELEASE_ENV), cargoReleaseProfileEnvs())
		assertEquals(
			listOf("base/lib/arm64-v8a/libfixture_app.so", "base/lib/x86_64/libfixture_app.so"),
			libraries("build/outputs/bundle/release/app-release.aab"),
		)
	}

	@Test
	fun releaseBuildDefersToCargoTomlReleaseProfile() {
		project.newFile("Cargo.toml").writeText(
			"""
			[package]
			name = "fixture-app"
			version = "0.1.0"
			edition = "2024"

			[profile.release]
			opt-level = 3
			""".trimIndent(),
		)

		build("cargoRelease", "-Pabis=x86_64")

		assertEquals(listOf(""), cargoReleaseProfileEnvs())
	}

	@Test
	fun releaseBuildDefersToCargoConfigReleaseProfile() {
		project.newFolder(".cargo")
		project.newFile(".cargo/config.toml").writeText(
			"""
			[profile.release]
			lto = "fat"
			""".trimIndent(),
		)

		build("cargoRelease", "-Pabis=x86_64")

		assertEquals(listOf(""), cargoReleaseProfileEnvs())
	}

	@Test
	fun releaseBuildPreservesCallerReleaseProfileEnvVars() {
		build("cargoRelease", "-Pabis=x86_64", extraEnv = mapOf("CARGO_PROFILE_RELEASE_LTO" to "fat"))

		assertEquals(
			listOf(
				"CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 " +
					"CARGO_PROFILE_RELEASE_LTO=fat " +
					"CARGO_PROFILE_RELEASE_OPT_LEVEL=2 " +
					"CARGO_PROFILE_RELEASE_PANIC=abort " +
					"CARGO_PROFILE_RELEASE_STRIP=true",
			),
			cargoReleaseProfileEnvs(),
		)
	}

	@Test
	fun aBuildTypeAddsToAndOverridesTheProjectsCargoSettings() {
		project.root.resolve("build.gradle.kts").appendText(
			"""

			gpui {
				features.add("logging")
				extraCargoArgs.add("--locked")
				environment.put("CARGO_PROFILE_RELEASE_LTO", "fat")
			}

			android {
				buildTypes {
					release {
						configure<io.github.namecallfilter.gpui.gradle.GpuiExtension> {
							profile = "dist"
							features.add("tracing")
							noDefaultFeatures = true
						}
					}
				}
			}
			""".trimIndent(),
		)

		build("cargoDebug", "cargoRelease", "-Pabis=x86_64")

		assertEquals(
			listOf(
				"ndk --platform 29 -t x86_64 -o <out> build --package fixture-app --profile dev --features logging --locked",
				"ndk --platform 29 -t x86_64 -o <out> build --package fixture-app --profile dist --features logging,tracing --no-default-features --locked",
			),
			cargoRuns().sorted(),
		)
		assertEquals(listOf("CARGO_PROFILE_RELEASE_LTO=fat", "CARGO_PROFILE_RELEASE_LTO=fat"), cargoReleaseProfileEnvs())
	}

	@Test
	fun anAbiThatTheNextBuildLeavesOutIsNotPackaged() {
		build("assembleDebug", "-Pabis=arm64-v8a,x86_64")
		build("assembleDebug", "-Pabis=x86_64")

		assertEquals(listOf("lib/x86_64/libfixture_app.so"), libraries("build/outputs/apk/debug/app-debug.apk"))
	}

	@Test
	fun aBuildFromTheConfigurationCacheStillRunsCargo() {
		build("assembleDebug", "-Pabis=x86_64", "--configuration-cache")
		val second = build("assembleDebug", "-Pabis=x86_64", "--configuration-cache")

		assertTrue(second.output, second.output.contains("Reusing configuration cache."))
		assertEquals(2, cargoRuns().size)
	}

	@Test
	fun cargoBuildsWithTheNewestNdkOfAnSdkWithoutTheOneThatAgpDefaultsTo() {
		val sdk = writeSdk("29.0.9", "29.0.14206865", "100.0.1")
		sdk.resolve("ndk/101.0.1").mkdirs()
		sdk.resolve("ndk/latest").mkdirs()

		build("cargoDebug")

		assertEquals(sdk.resolve("ndk/100.0.1"), cargoNdk())
	}

	@Test
	fun cargoBuildsWithTheNdkThatTheAppNames() {
		val sdk = writeSdk("29.0.14206865", "30.0.16248370")
		project.root.resolve("build.gradle.kts").appendText("\nandroid.ndkVersion = \"29.0.14206865\"\n")

		build("cargoDebug")

		assertEquals(sdk.resolve("ndk/29.0.14206865"), cargoNdk())
	}

	@Test
	fun aDebugBuildInWasmModeHasTheModuleAndTheRuntimeLibraryAndAReleaseBuildItsOwnLibrary() {
		writeWasmLibrary()

		build(":assembleDebug", ":assembleRelease", "-Pgpui.wasm=true", "-Pabis=x86_64", "--configuration-cache")

		assertEquals(
			listOf(
				"build --package fixture-app --profile release --lib --target wasm32-unknown-unknown --message-format=json-render-diagnostics",
				"ndk --platform 29 -t x86_64 -o <out> build --package fixture-app --profile release",
				"ndk --platform 29 -t x86_64 -o <out> build --package gpui-android-wasm --profile dev",
			),
			cargoRuns().sorted(),
		)
		assertEquals(listOf("lib/x86_64/libgpui_android_wasm.so"), libraries("build/outputs/apk/debug/app-debug.apk"))
		assertEquals("the module of fixture", asset("build/outputs/apk/debug/app-debug.apk", "fixture-app.wasm"))
		assertEquals(
			mapOf("io.github.namecallfilter.gpui.library" to "gpui_android_wasm", "io.github.namecallfilter.gpui.wasm" to "fixture-app.wasm"),
			metaData("debug"),
		)
		assertEquals(listOf("lib/x86_64/libfixture_app.so"), libraries("build/outputs/apk/release/app-release-unsigned.apk"))
		assertEquals(mapOf("io.github.namecallfilter.gpui.library" to "fixture_app"), metaData("release"))
	}

	@Test
	fun aFlavorRunsInWasmModeWithItsOwnPackageAndProfile() {
		writeWasmLibrary()
		project.root.resolve("build.gradle.kts").appendText(
			"""

			android {
				flavorDimensions += "app"
				productFlavors {
					create("dev") {
						configure<io.github.namecallfilter.gpui.gradle.GpuiExtension> {
							cargoPackage = "dev-app"
							wasm = true
							wasmProfile = "dev"
						}
					}
					create("prod")
				}
			}
			""".trimIndent(),
		)

		build(":assembleDevDebug", ":assembleProdDebug", "-Pabis=x86_64")

		assertEquals(
			listOf(
				"build --package dev-app --profile dev --lib --target wasm32-unknown-unknown --message-format=json-render-diagnostics",
				"ndk --platform 29 -t x86_64 -o <out> build --package fixture-app --profile dev",
				"ndk --platform 29 -t x86_64 -o <out> build --package gpui-android-wasm --profile dev",
			),
			cargoRuns().sorted(),
		)
		assertEquals("the module of dev", asset("build/outputs/apk/dev/debug/app-dev-debug.apk", "dev-app.wasm"))
		assertEquals("dev-app.wasm", metaData("devDebug")["io.github.namecallfilter.gpui.wasm"])
		assertEquals(listOf("lib/x86_64/libfixture_app.so"), libraries("build/outputs/apk/prod/debug/app-prod-debug.apk"))
	}

	// The app's manifest names its own library, and the runtime library is the `:wasm` project's, as in a build from a
	// checkout of gpui-android.
	private fun writeWasmLibrary() {
		project.root.resolve("src/main/AndroidManifest.xml").writeText(
			"""
			<manifest xmlns:android="http://schemas.android.com/apk/res/android">
				<application>
					<meta-data android:name="io.github.namecallfilter.gpui.library" android:value="fixture_app" />
				</application>
			</manifest>
			""".trimIndent(),
		)
		project.root.resolve("settings.gradle.kts").appendText("\ninclude(\":wasm\")\n")
		project.root.resolve("build.gradle.kts").appendText(
			"""

			configurations.configureEach {
				resolutionStrategy.dependencySubstitution {
					substitute(module("io.github.namecallfilter.gpui:wasm")).using(project(":wasm"))
				}
			}
			""".trimIndent(),
		)
		project.newFolder("wasm")
		project.newFile("wasm/build.gradle.kts").writeText(
			"""
			plugins {
				id("com.android.library")
				id("io.github.namecallfilter.gpui")
			}

			android {
				namespace = "io.github.namecallfilter.gpui.wasm"
				compileSdk = 37
				defaultConfig {
					minSdk = 29
				}
				packaging.jniLibs.keepDebugSymbols += "**/*.so"
			}

			gpui {
				cargoPackage = "gpui-android-wasm"
			}
			""".trimIndent(),
		)
	}

	private fun writeSdk(vararg ndks: String): File {
		val sdk = project.newFolder("sdk")
		for (version in ndks) {
			val ndk = sdk.resolve("ndk/$version")
			ndk.resolve("toolchains").mkdirs()
			ndk.resolve("source.properties").writeText("Pkg.Revision = $version\n")
		}
		project.newFile("local.properties").writeText("sdk.dir=${sdk.invariantSeparatorsPath}\n")
		return sdk
	}

	private fun cargoNdk() = File(fakeCargo.resolveSibling("ndk.txt").readText())

	private fun build(vararg arguments: String, extraEnv: Map<String, String> = emptyMap()): BuildResult {
		val baseEnv = System.getenv().filterKeys { !it.uppercase().startsWith("CARGO_PROFILE_RELEASE_") }
		val environment = baseEnv + ("CARGO" to fakeCargo.path) + extraEnv
		return GradleRunner.create()
			.withProjectDir(project.root)
			.withPluginClasspath()
			.withEnvironment(environment)
			.withArguments(*arguments, "--stacktrace")
			.build()
	}

	private fun cargoReleaseProfileEnvs(): List<String> = fakeCargo.resolveSibling("env.txt").readLines()

	private fun cargoRuns(): List<String> {
		val out = Regex(" -o (\\S+) ")
		return fakeCargo.resolveSibling("args.txt").readLines().map { run ->
			val directory = out.find(run)?.groupValues?.get(1) ?: return@map run
			assertTrue(directory, File(directory).startsWith(project.root))
			run.replace(directory, "<out>")
		}
	}

	private fun libraries(archive: String): List<String> = ZipFile(project.root.resolve(archive)).use { zip ->
		zip.entries().asSequence().map { it.name }.filter { it.endsWith(".so") }.sorted().toList()
	}

	private fun asset(archive: String, name: String): String = ZipFile(project.root.resolve(archive)).use { zip ->
		zip.getInputStream(checkNotNull(zip.getEntry("assets/$name")) { "$archive has no asset $name" }).reader().readText()
	}

	// The `<meta-data>` of the variant's merged manifest's `<application>`, by name.
	private fun metaData(variant: String): Map<String, String> {
		val manifest = project.root.resolve("build/intermediates/merged_manifest/$variant")
			.walk().single { it.name == "AndroidManifest.xml" }
		val document = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder().parse(manifest)
		val android = "http://schemas.android.com/apk/res/android"
		val entries = document.getElementsByTagName("meta-data")
		return (0 until entries.length).map { entries.item(it) as Element }
			.filter { it.parentNode.nodeName == "application" }
			.associate { it.getAttributeNS(android, "name") to it.getAttributeNS(android, "value") }
	}

	companion object {
		private const val DEFAULT_RELEASE_ENV =
			"CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 " +
				"CARGO_PROFILE_RELEASE_LTO=thin " +
				"CARGO_PROFILE_RELEASE_OPT_LEVEL=2 " +
				"CARGO_PROFILE_RELEASE_PANIC=abort " +
				"CARGO_PROFILE_RELEASE_STRIP=true"

		@get:ClassRule
		@JvmStatic
		val tools = TemporaryFolder()

		private lateinit var fakeCargo: File

		@BeforeClass
		@JvmStatic
		fun compileFakeCargo() {
			val source = tools.newFile("fake-cargo.rs")
			source.writeText(checkNotNull(GpuiPluginTest::class.java.getResource("/fake-cargo.rs")).readText())
			fakeCargo = tools.newFolder("bin").resolve(if (File.separatorChar == '\\') "cargo.exe" else "cargo")
			val rustc = ProcessBuilder("rustc", "--edition", "2024", "-o", fakeCargo.path, source.path).inheritIO().start()
			check(rustc.waitFor() == 0) { "rustc failed to compile the stand-in for Cargo" }
		}
	}
}
