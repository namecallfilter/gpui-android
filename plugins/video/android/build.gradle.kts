plugins {
	id("com.android.library")
	id("com.vanniktech.maven.publish")
}

// The Android half of the `gpui-android-video` crate, which the app's Android build depends on.
android {
	namespace = "io.github.namecallfilter.gpui.video"
	compileSdk = 37

	defaultConfig {
		minSdk = 29
	}

	lint {
		checkOnly += "NewApi"
	}

	// The tests read the strings and icons of Media3's media notification.
	testOptions.unitTests.isIncludeAndroidResources = true
}

androidComponents.onVariants { variant ->
	// The stream that the video fixture plays.
	variant.hostTests.values.forEach { it.sources.resources?.addStaticSourceDirectory("../../../android/fixtures/src/video/assets") }
}

mavenPublishing {
	publishToMavenCentral()
	signAllPublications()
	pom {
		name = "gpui-android video"
		description = "The Android half of the gpui-android-video plugin."
	}
}

apply(from = "../../../android/publishing.gradle.kts")

dependencies {
	implementation(project(":host"))
	api("androidx.media3:media3-exoplayer:1.11.1")
	api("androidx.media3:media3-ui:1.11.1")
	api("androidx.media3:media3-session:1.11.1")
	implementation("androidx.media3:media3-exoplayer-hls:1.11.1")
	testImplementation("androidx.media3:media3-test-utils-robolectric:1.11.1")
	testImplementation("junit:junit:4.13.2")
	testImplementation("org.robolectric:robolectric:4.18.1")
}
