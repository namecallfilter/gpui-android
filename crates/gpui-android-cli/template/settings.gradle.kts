pluginManagement {
{{checkout}}	includeBuild("{{gpui}}/android/gradle-plugin")
	repositories {
		google()
		mavenCentral()
		gradlePluginPortal()
	}
{{published}}	plugins {
{{published}}		id("io.github.namecallfilter.gpui") version "{{version}}"
{{published}}	}
}

dependencyResolutionManagement {
	repositoriesMode = RepositoriesMode.FAIL_ON_PROJECT_REPOS
	repositories {
		google()
		mavenCentral()
	}
}

rootProject.name = "{{name}}"

{{checkout}}// The host, and the library that runs the app in WASM mode, are built from the checkout of gpui-android that the app's
{{checkout}}// library is, so that they speak the same wire format.
{{checkout}}includeBuild("{{gpui}}/android") {
{{checkout}}	dependencySubstitution {
{{checkout}}		substitute(module("io.github.namecallfilter.gpui:host")).using(project(":host"))
{{checkout}}		substitute(module("io.github.namecallfilter.gpui:wasm")).using(project(":wasm"))
{{checkout}}	}
{{checkout}}}
include(":app")
