package io.github.namecallfilter.gpui

import java.io.File
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BaselineProfileTest {
	@Test
	fun everyClassNamedInTheBaselineProfileExistsInTheHost() {
		val profile = File("src/main/baseline-prof.txt")
		assertTrue("${profile.path} exists", profile.isFile)
		val loader = checkNotNull(GpuiView::class.java.classLoader)
		val topLevel = Regex("""^L(io/github/namecallfilter/gpui/[^$;]+);$""")
		val classes = profile.readLines().mapNotNull { topLevel.matchEntire(it.trim())?.groupValues?.get(1) }
		assertTrue("the baseline profile names host classes", classes.isNotEmpty())
		for (name in classes) {
			assertNotNull("baseline-prof.txt names missing class $name", loader.getResource("$name.class"))
		}
	}
}
