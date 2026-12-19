package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.HorizontalScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class CarouselsTest {
	@Test
	fun aMultiBrowseCarouselShowsLargeItemsFromItsStartAndSmallerOnesToItsEnd() {
		show { scenario ->
			val (carousel, shown, large) = onActivity(scenario) { activity ->
				val carousel = onScreen(carousel(activity, "Browse 1"))
				val shown = (1..ITEMS).map { onScreen(mask(activity, "Browse $it")) }.filter { it.left < carousel.right - 1 }
				Triple(carousel, shown, large(activity, "Browse 1"))
			}
			val density = density(scenario)
			assertNear("the first item is at the carousel's start", carousel.left, shown.first().left)
			assertNear("the first item is large", large, shown.first().width())
			for ((before, after) in shown.zipWithNext()) {
				assertNear("each item is 8 dp after the one before it", before.right + (SPACING * density).roundToInt(), after.left)
				assertTrue("each item is as wide as the one before it or narrower: $shown", after.width() <= before.width() + 1)
			}
			assertNear("the last item ends at the carousel's end", carousel.right, shown.last().right)
			assertTrue("the last item is from 40 to 56 dp wide: $shown", shown.last().width() / density in 39f..57f)
			assertTrue("the carousel shows large and smaller items: $shown", shown.last().width() < large)
		}
	}

	@Test
	fun aFlingTakesTheMultiBrowseCarouselOnAnItemHoweverFast() {
		show { scenario ->
			flingFrom(scenario, "Browse 1", -1)
			awaitAtStart(scenario, "Browse 2")
		}
	}

	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun aMultiBrowseCarouselShownFromRightToLeftStartsAtItsRightAndAFlingRightTakesItOn() = inArabic {
		show { scenario ->
			awaitAtStart(scenario, "Browse 1")
			val (first, second) = onActivity(scenario) { activity -> listOf("Browse 1", "Browse 2").map { onScreen(mask(activity, it)) } }
			assertTrue("the second item is left of the first: $second, $first", second.right < first.left)
			flingFrom(scenario, "Browse 1", 1)
			awaitAtStart(scenario, "Browse 2")
		}
	}

	@Test
	fun aScreenReaderScrollsTheMultiBrowseCarouselAnItemAtATime() {
		show { scenario ->
			val scroll = { action: Int -> onActivity(scenario) { carousel(it, "Browse 1").performAccessibilityAction(action, null) } }
			assertTrue("the carousel scrolls forward", scroll(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD))
			awaitAtStart(scenario, "Browse 2")
			assertTrue("the carousel scrolls forward again", scroll(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD))
			awaitAtStart(scenario, "Browse 3")
			assertTrue("the carousel scrolls back", scroll(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD))
			awaitAtStart(scenario, "Browse 2")
		}
	}

	@Test
	fun aFlingTakesTheHeroCarouselToTheNextItemLargeInItsMiddle() {
		show { scenario ->
			flingFrom(scenario, "Hero 1", -1)
			val centered = {
				onActivity(scenario) { activity ->
					val carousel = onScreen(carousel(activity, "Hero 2"))
					val hero = onScreen(mask(activity, "Hero 2"))
					abs(hero.centerX() - carousel.centerX()) <= 1 && abs(hero.width() - large(activity, "Hero 2")) <= 1
				}
			}
			await("Hero 2 to be large in the carousel's middle") { centered() }
			SystemClock.sleep(500)
			assertTrue("Hero 2 stays large in the carousel's middle", centered())
		}
	}

	@Test
	fun aTapOnAnItemOpensIt() {
		show { scenario ->
			tap(texts(scenario) { texts -> texts.any { it.text == "Browse 1" } }.first { it.text == "Browse 1" })
			texts(scenario) { texts -> texts.any { it.text == "Opened Browse 1" } }
		}
	}

	@Test
	fun aTapThatStopsTheCarouselSettlingOpensNoItem() {
		show { scenario ->
			onActivity(scenario) { activity ->
				// A screen reader's scroll starts a settle, which the touch stops before a frame moves the carousel: a touch
				// injected after it waits on the app for longer than a settle takes on a slow emulator.
				carousel(activity, "Browse 1").performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, null)
				val item = onScreen(mask(activity, "Browse 1"))
				val window = IntArray(2).also(activity.window.decorView::getLocationOnScreen)
				val down = SystemClock.uptimeMillis()
				for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
					val x = (item.centerX() - window[0]).toFloat()
					val y = (item.centerY() - window[1]).toFloat()
					val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
					event.source = InputDevice.SOURCE_TOUCHSCREEN
					activity.window.decorView.dispatchTouchEvent(event)
					event.recycle()
				}
			}
			awaitAtStart(scenario, "Browse 1")
			assertTrue("no item opened", texts(scenario) { true }.any { it.text == "Opened none" })
		}
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			choose("Carousels")
			texts(scenario) { texts -> texts.any { it.text == "Browse 1" } && texts.any { it.text == "Hero 1" } }
			check(scenario)
		}
	}

	private fun awaitAtStart(scenario: ActivityScenario<GpuiActivity>, item: String) {
		val atStart = {
			onActivity(scenario) { activity ->
				val carousel = onScreen(carousel(activity, item))
				val mask = onScreen(mask(activity, item))
				val rtl = activity.findViewById<View>(android.R.id.content).layoutDirection == View.LAYOUT_DIRECTION_RTL
				val off = if (rtl) mask.right - carousel.right else mask.left - carousel.left
				abs(off) <= 1 && abs(mask.width() - large(activity, item)) <= 1
			}
		}
		await("$item to be large at its carousel's start") { atStart() }
		SystemClock.sleep(500)
		assertTrue("$item stays large at its carousel's start", atStart())
	}

	private fun flingFrom(scenario: ActivityScenario<GpuiActivity>, item: String, direction: Int) {
		val from = onActivity(scenario) { onScreen(mask(it, item)) }
		val to = Rect(from).apply { offset((direction * FLUNG * density(scenario)).roundToInt(), 0) }
		fling(Text("", from), Text("", to))
	}

	private fun density(scenario: ActivityScenario<GpuiActivity>): Float =
		onActivity(scenario) { it.resources.displayMetrics.density }

	private fun around(activity: GpuiActivity, item: String): List<View> =
		generateSequence<View>(textNode(activity, item).host) { it.parent as? View }.toList()

	private fun carousel(activity: GpuiActivity, item: String): HorizontalScrollView =
		around(activity, item).filterIsInstance<HorizontalScrollView>().first()

	private fun mask(activity: GpuiActivity, item: String): ViewGroup {
		val content = carousel(activity, item).getChildAt(0)
		return around(activity, item).first { it.parent === content } as ViewGroup
	}

	private fun large(activity: GpuiActivity, item: String): Int = mask(activity, item).getChildAt(0).width

	private fun assertNear(message: String, expected: Int, actual: Int) =
		assertTrue("$message: $actual, not $expected", abs(actual - expected) <= 1)

	private companion object {
		const val ITEMS = 10

		const val SPACING = 8

		const val FLUNG = 100
	}
}
