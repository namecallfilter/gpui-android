plugins {
	id("com.android.application")
	id("io.github.namecallfilter.gpui")
}

// The screens of `benchmarks/gpui` in gpui-android. The root project builds it as it builds `:compose`.
android {
	namespace = "io.github.namecallfilter.gpui.bench.gpui"
	compileSdk = 37

	defaultConfig {
		applicationId = "io.github.namecallfilter.gpui.bench.gpui"
		minSdk = 29
		targetSdk = 37
		versionCode = 1
		versionName = "0.0.0"
	}
}

gpui {
	cargoPackage = "bench_gpui"
}

dependencies {
	implementation("io.github.namecallfilter.gpui:host")
	// Installs the baseline profile on a device that has not compiled the app with it, as Compose has it do in its app.
	implementation("androidx.profileinstaller:profileinstaller:1.4.1")
}
