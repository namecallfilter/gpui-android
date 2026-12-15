plugins {
	id("com.android.application")
	id("io.github.namecallfilter.gpui")
}

android {
	namespace = "io.github.namecallfilter.gpui.example.catalog"
	compileSdk = 37

	defaultConfig {
		applicationId = "io.github.namecallfilter.gpui.example.catalog"
		minSdk = 29
		targetSdk = 37
		versionCode = 1
		versionName = "0.1.0"
	}
}

gpui {
	cargoPackage = "catalog"
}

dependencies {
	implementation("io.github.namecallfilter.gpui:host")
}
