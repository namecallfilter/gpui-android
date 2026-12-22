package io.github.namecallfilter.gpui.examples

import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BlocksTest {
	@Test
	fun onlyANoteThatIsCutHasAButtonThatShowsTheRestOfIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val cut = texts(scenario) { texts -> texts.any { it.text == MORE } }
			assertEquals("the buttons of $cut", 1, cut.count { it.text == MORE })
			val note = cut.first { it.text.startsWith(NOTE) }

			tap(cut.first { it.text == MORE })
			texts(scenario) { texts ->
				texts.none { it.text == MORE } && texts.first { it.text.startsWith(NOTE) }.bounds.height() > note.bounds.height()
			}
		}
	}

	private companion object {
		const val MORE = "Show more"
		const val NOTE = "Coffee keeps"
	}
}
