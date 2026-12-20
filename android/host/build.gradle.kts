plugins {
	id("com.android.library")
	id("com.vanniktech.maven.publish")
}

android {
	namespace = "io.github.namecallfilter.gpui"
	compileSdk = 37

	defaultConfig {
		minSdk = 29
		consumerProguardFiles("consumer-rules.pro")
	}

	lint {
		checkOnly += "NewApi"
	}
}

mavenPublishing {
	publishToMavenCentral()
	signAllPublications()
	pom {
		name = "gpui-android host"
		description = "The Android view host and runtime of gpui-android apps."
	}
}

apply(from = "../publishing.gradle.kts")

dependencies {
	// An app's methods and streams are suspending functions and flows.
	api("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
	// The contracts of the system's pickers, and the class that GpuiActivity extends.
	api("androidx.activity:activity:1.10.1")
	implementation("androidx.core:core:1.16.0")
	// Passkeys. Before Android 14 it needs `credentials-play-services-auth`, which an app that wants passkeys there adds.
	implementation("androidx.credentials:credentials:1.6.0")
	// The class of a list that an app's list customizer is given.
	api("androidx.recyclerview:recyclerview:1.4.0")
	// The shapes that Material's loading indicator morphs through as a list is pulled to refresh and while it refreshes.
	implementation("androidx.graphics:graphics-shapes:1.0.1")
	// An app sets up the image loader that the host uses through Coil's own API.
	api("io.coil-kt.coil3:coil:3.6.3")
	// Coil finds the decoders of animated images and of SVGs in these by itself, also in an image loader that the app sets up.
	implementation("io.coil-kt.coil3:coil-gif:3.6.3")
	implementation("io.coil-kt.coil3:coil-svg:3.6.3")
	// Already brought in by coil-svg; used directly for custom arbitrary SVG documents in SvgNodeView.
	implementation("com.caverock:androidsvg-aar:1.4")
	// An app's image request interceptors set headers with Coil's NetworkHeaders, and an app can give
	// its image loader its own OkHttp client with OkHttpNetworkFetcherFactory.
	api("io.coil-kt.coil3:coil-network-okhttp:3.6.3")
	testImplementation("junit:junit:4.13.2")
	testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.10.2")
	// Android's own `org.json` only throws in the tests that run on the build machine.
	testImplementation("org.json:json:20250517")
}
