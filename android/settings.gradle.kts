pluginManagement {
	includeBuild("gradle-plugin")
	repositories {
		google()
		mavenCentral()
		gradlePluginPortal()
	}
}

dependencyResolutionManagement {
	repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
	repositories {
		google()
		mavenCentral()
	}
}

rootProject.name = "gpui-android"

include(":host")
include(":wasm")
include(":fixtures")
// The Android halves of the plugins in `plugins/`.
include(":video", ":webview")
project(":video").projectDir = file("../plugins/video/android")
project(":webview").projectDir = file("../plugins/webview/android")
