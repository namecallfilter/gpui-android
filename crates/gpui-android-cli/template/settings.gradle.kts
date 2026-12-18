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

// The host is built from the checkout of gpui-android that the app's library is, so that the two speak the same wire
// format.
includeBuild("{{gpui}}/android") {
	dependencySubstitution {
		substitute(module("io.github.namecallfilter.gpui:host")).using(project(":host"))
	}
}
include(":app")
