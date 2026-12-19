plugins {
	id("com.android.library") version "9.2.0" apply false
	// AGP compiles Kotlin with this Kotlin Gradle plugin, as Coil in the host's API needs a newer one than AGP's.
	id("org.jetbrains.kotlin.android") version "2.4.10" apply false
	id("io.github.namecallfilter.gpui") apply false
	id("org.jetbrains.kotlin.plugin.compose") version "2.4.10" apply false
	id("com.vanniktech.maven.publish") version "0.37.0" apply false
}
