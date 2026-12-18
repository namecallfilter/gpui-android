plugins {
	id("com.android.library")
	id("io.github.namecallfilter.gpui")
	id("com.vanniktech.maven.publish")
}

// The library of `gpui-android-wasm`, which the Gradle plugin adds to an app in WASM mode.
android {
	namespace = "io.github.namecallfilter.gpui.wasm"
	compileSdk = 37

	defaultConfig {
		minSdk = 29
	}
}

gpui {
	cargoPackage = "gpui-android-wasm"
}

mavenPublishing {
	publishToMavenCentral()
	signAllPublications()
	pom {
		name = "gpui-android WASM mode"
		description = "The library that runs a gpui-android app in WASM mode, which the Gradle plugin adds to the app."
	}
}

apply(from = "../publishing.gradle.kts")
