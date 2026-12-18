package com.example.{{library}}

import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AppTest {
	@Test
	fun addOneAddsOneToTheCount() {
		ActivityScenario.launch(GpuiActivity::class.java).use {
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			val count = { count: Int -> By.res("count").hasDescendant(By.text("Count: $count")) }
			assertTrue("the count starts at 0", device.wait(Until.hasObject(count(0)), 10_000))
			device.findObject(By.res("add-one")).click()
			assertTrue("the count goes to 1", device.wait(Until.hasObject(count(1)), 10_000))
		}
	}
}
