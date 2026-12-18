pluginManagement {
	includeBuild("../../android/gradle-plugin")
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

rootProject.name = "media"

// The host and the video plugin's Android half are built from the checkout of gpui-android that the app's library is,
// so that they speak the same wire format and plugin methods.
includeBuild("../../android") {
	dependencySubstitution {
		substitute(module("io.github.namecallfilter.gpui:host")).using(project(":host"))
		substitute(module("io.github.namecallfilter.gpui:video")).using(project(":video"))
	}
}
include(":app")
