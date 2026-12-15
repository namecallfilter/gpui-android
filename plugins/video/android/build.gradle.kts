plugins {
	id("com.android.library")
	id("com.vanniktech.maven.publish")
}

// The Android half of the `gpui-native-video` crate, which the app's Android build depends on.
android {
	namespace = "io.github.namecallfilter.gpui.video"
	compileSdk = 37

	defaultConfig {
		minSdk = 29
	}

	lint {
		checkOnly += "NewApi"
	}
}

mavenPublishing {
	publishToMavenCentral()
	signAllPublications()
	pom {
		name = "gpui-native video"
		description = "The Android half of the gpui-native-video plugin."
	}
}

apply(from = "../../../android/publishing.gradle.kts")

dependencies {
	implementation(project(":host"))
	api("androidx.media3:media3-exoplayer:1.11.1")
	api("androidx.media3:media3-ui:1.11.1")
}
