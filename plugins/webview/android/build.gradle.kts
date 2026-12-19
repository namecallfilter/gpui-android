plugins {
	id("com.android.library")
	id("com.vanniktech.maven.publish")
}

// The Android half of the `gpui-android-webview` crate, which the app's Android build depends on.
android {
	namespace = "io.github.namecallfilter.gpui.webview"
	compileSdk = 37

	defaultConfig {
		minSdk = 29
	}

	lint {
		checkOnly += "NewApi"
	}

	// The tests read the styles that a page's theme lays over its context's.
	testOptions.unitTests.isIncludeAndroidResources = true
}

mavenPublishing {
	publishToMavenCentral()
	signAllPublications()
	pom {
		name = "gpui-android webview"
		description = "The Android half of the gpui-android-webview plugin."
	}
}

apply(from = "../../../android/publishing.gradle.kts")

dependencies {
	implementation(project(":host"))
	implementation("androidx.webkit:webkit:1.18.0")
	testImplementation("junit:junit:4.13.2")
	// Android's own `org.json` only throws in the tests that run on the build machine.
	testImplementation("org.json:json:20250517")
	testImplementation("org.robolectric:robolectric:4.18.1")
}
