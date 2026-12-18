pluginManagement {
	includeBuild("{{gpui}}/android/gradle-plugin")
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

rootProject.name = "{{name}}"

// The host, and the library that runs the app in WASM mode, are built from the checkout of gpui-android that the app's
// library is, so that they speak the same wire format.
includeBuild("{{gpui}}/android") {
	dependencySubstitution {
		substitute(module("io.github.namecallfilter.gpui:host")).using(project(":host"))
		substitute(module("io.github.namecallfilter.gpui:wasm")).using(project(":wasm"))
	}
}
include(":app")
