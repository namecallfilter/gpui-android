// Applied by each project that publishes to Maven Central, the Gradle plugin's own build included.
group = "io.github.namecallfilter.gpui"
version = "0.4.2"

val repository = "github.com/namecallfilter/gpui-android"

configure<PublishingExtension> {
	publications.withType<MavenPublication>().configureEach {
		pom {
			url = "https://$repository"
			licenses {
				license {
					name = "Apache-2.0"
					url = "https://www.apache.org/licenses/LICENSE-2.0.txt"
				}
			}
			developers {
				developer {
					id = "namecallfilter"
					name = "namecallfilter"
					url = "https://github.com/namecallfilter"
				}
			}
			scm {
				url = "https://$repository"
				connection = "scm:git:https://$repository.git"
				developerConnection = "scm:git:ssh://git@$repository.git"
			}
		}
	}
}

// Without a key, only an upload to Maven Central fails; publishing to the local repository skips signing.
configure<SigningExtension> {
	setRequired { gradle.taskGraph.allTasks.any { it.name.endsWith("ToMavenCentralRepository") } }
}
