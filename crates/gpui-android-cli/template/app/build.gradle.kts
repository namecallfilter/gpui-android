plugins {
	id("com.android.application")
	id("io.github.namecallfilter.gpui")
}

android {
	namespace = "{{app-id}}"
	compileSdk = 37

	defaultConfig {
		applicationId = "{{app-id}}"
		minSdk = 29
		targetSdk = 37
		versionCode = 1
		versionName = "0.1.0"
		testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
	}
}

gpui {
	cargoPackage = "{{name}}"
}

dependencies {
	implementation("io.github.namecallfilter.gpui:host:{{version}}")
	androidTestImplementation("androidx.test:core:1.7.0")
	androidTestImplementation("androidx.test:runner:1.7.0")
	androidTestImplementation("androidx.test.ext:junit:1.3.0")
	androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}
