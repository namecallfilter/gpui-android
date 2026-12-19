package io.github.namecallfilter.gpui.examples

import android.app.ActivityManager
import android.content.Intent
import android.os.Build
import android.view.KeyEvent
import androidx.activity.OnBackPressedCallback
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BackTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	@Test
	fun backClosesTheLastPageOpened() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Open page") }
			await(scenario, "Pages: ${pages + 2}")

			back()
			await(scenario, "Pages: ${pages + 1}", "Last back: page ${pages + 2} at once")
			back()
			await(scenario, "Pages: $pages", "Last back: page ${pages + 1} at once")
		}
	}

	@Test
	fun aCallbackTheActivityAddsAfterTheAppTakesBackComesFirstUntilItIsRemoved() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Open page") }
			await(scenario, "Pages: ${pages + 1}")
			var taken = 0
			val callback = object : OnBackPressedCallback(true) {
				override fun handleOnBackPressed() {
					taken += 1
				}
			}
			scenario.onActivity { it.onBackPressedDispatcher.addCallback(callback) }

			back()
			await("the activity's callback to take back") { onActivity(scenario) { taken == 1 } }
			scenario.onActivity { callback.remove() }
			back()
			await(scenario, "Pages: $pages", "Last back: page ${pages + 1} at once")
			assertEquals("the app took the second back alone", 1, onActivity(scenario) { taken })
		}
	}

	// Android shows a gesture's progress to a callback from Android 14 on.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureSaysItIsOneAndTheBackKeyAfterItDoesNot() = byGestures { scenario ->
		val pages = reset(scenario)
		scenario.onActivity { click(it, "Open page") }
		scenario.onActivity { click(it, "Open page") }
		await(scenario, "Pages: ${pages + 2}")

		EdgeFinger(scenario, fromRight = false).use { it.moveTo(1 / 2f) }
		await(scenario, "Pages: ${pages + 1}", "Last back: page ${pages + 2} gesture")
		back()
		await(scenario, "Pages: $pages", "Last back: page ${pages + 1} at once")
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureSlidesTheSheetOffTheSideItComesFromAndBackClosesItOnceItIsOff() = slideOffEachSide()

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureSlidesTheSheetOffTheSideItComesFromInAnAppShownFromRightToLeft() = inArabic(::slideOffEachSide)

	private fun slideOffEachSide() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			for (fromRight in listOf(false, true)) {
				val (width, drawn) = openSheet(scenario, pages)
				slideOff(scenario, pages, width, drawn, fromRight)
			}
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aCancelledBackGestureSlidesTheSheetBackAndTheNextStartsFromThere() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			val lastBack = lastBack(scenario)
			val (width, drawn) = openSheet(scenario, pages)
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario, drawn, 1)
				finger.moveTo(0f)
			}
			await("the sheet to slide back") { onActivity(scenario) { drawn.last() } == 0f }
			await(scenario, "Pages: $pages", lastBack, sheet = "Sheet: open")

			// Had back closed the sheet, this gesture would go elsewhere, and had the sheet not slid all the way back, it
			// would not move the sheet. It comes from the other side, toward which nothing else would move the sheet.
			slideOff(scenario, pages, width, drawn, fromRight = true)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureWhoseSheetClosesBeforeItEndsGoesNowhere() = byGestures { scenario ->
		withAnimators(scenario) {
			// Back would go to the page once the sheet is closed.
			val pages = reset(scenario) + 1
			scenario.onActivity { click(it, "Open page") }
			val lastBack = lastBack(scenario)
			openSheet(scenario, pages).let { (_, drawn) ->
				EdgeFinger(scenario, fromRight = false).use { finger ->
					finger.moveTo(1 / 3f)
					awaitFollowed(scenario, drawn, 1)
					scenario.onActivity { click(it, "Sheet") }
					await(scenario, "Pages: $pages", lastBack)
					finger.moveTo(1 / 2f)
					texts(scenario) { it.size >= LINES && it[SLID].text == "Slid: 0.00" }
				}
			}

			// Had back gone to the page, it would be closed, and had the sheet's value not slid back to 0, this gesture
			// would not move the sheet.
			val (width, drawn) = openSheet(scenario, pages)
			await("the sheet to be back where it rests") { onActivity(scenario) { drawn.lastOrNull() } == 0f }
			slideOff(scenario, pages, width, drawn, fromRight = false)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureUnderWayAsTheAppsViewDetachesLeavesTheSheetWhereItRests() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			val lastBack = lastBack(scenario)
			val (width, drawn) = openSheet(scenario, pages)
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario, drawn, 1)
				scenario.onActivity(::reattach)
			}
			// The app, which is told where the sheet is as it moves, makes the value again where it was last told.
			await("the sheet to be back where it rests") { onActivity(scenario) { drawn.last() } == 0f }
			await(scenario, "Pages: $pages", lastBack, sheet = "Sheet: open")
			slideOff(scenario, pages, width, drawn, fromRight = true)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun theAppTakesTheSheetOverFromABackGestureThatThenGoesNowhere() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			val lastBack = lastBack(scenario)
			val (width, drawn) = openSheet(scenario, pages)
			EdgeFinger(scenario, fromRight = true).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario, drawn, -1)
				scenario.onActivity { click(it, "Slide sheet") }
			}

			// The app closes the sheet once it has slid it off to the right, as back does not.
			await(scenario, "Pages: $pages", lastBack)
			val last = onActivity(scenario) { drawn.filterNotNull().last() }
			assertEquals("the app slid the sheet all the way off to the right before it closed it", width, last, 1f)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureWhosePageAValueHidesBeforeItEndsGoesNowhere() = byGestures { scenario ->
		withAnimators(scenario) {
			// Back would go to the page beneath once the veiled page is hidden.
			val pages = reset(scenario) + 1
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Veiled page") }
			await(scenario, "Pages: $pages", veiled = "Veiled page: open")
			val lastBack = lastBack(scenario)
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				await("the veiled page to follow the finger") { (veiledSlid(scenario) ?: 0f) > 0 }
				scenario.onActivity { click(it, "Veil") }
				awaitShown(scenario, VEILED_TEXT, shown = false)
				finger.moveTo(1 / 2f)
			}
			// Had the gesture gone on, the page would slide all the way off and close.
			await("the veiled page to be back where it rests") { veiledSlid(scenario) == 0f }
			await(scenario, "Pages: $pages", lastBack, veiled = "Veiled page: open")
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureWhoseSheetClosesAsItSettlesGoesNowhere() = byGestures { scenario ->
		withAnimators(scenario, durationScale = SLOW) {
			val pages = reset(scenario)
			val lastBack = lastBack(scenario)
			val (width, drawn) = openSheet(scenario, pages)
			var held = 0f
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				awaitFollowed(scenario, drawn, 1)
				held = onActivity(scenario) { drawn.filterNotNull().last() }
			}
			// Neither waits for the main thread to be idle, which the settle, slowed, can keep a slow device from being.
			await("the sheet to settle on past where the finger left it") { now { drawn.lastOrNull() ?: 0f } > (held + width) / 2 }
			now { click(it, "Sheet") }
			await(scenario, "Pages: $pages", lastBack)
			texts(scenario) { it.size >= LINES && it[SLID].text == "Slid: 0.00" }
		}
	}

	// The host stops taking back once it shows no page that takes it, and Android calls the gesture off then.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureWhoseOnlyPageAValueHidesSlidesThePageBack() = byGestures { scenario ->
		withAnimators(scenario) {
			openVeiledPageAlone(scenario)
			val lastBack = lastBack(scenario)
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				await("the veiled page to follow the finger") { (veiledSlid(scenario) ?: 0f) > 0 }
				scenario.onActivity { click(it, "Veil") }
				awaitShown(scenario, VEILED_TEXT, shown = false)
				await("the veiled page to be back where it rests") { veiledSlid(scenario) == 0f }
				await(scenario, "Pages: 0", lastBack, veiled = "Veiled page: open")
			}
		}
	}

	// A gesture whose value hides the page it slides as it settles has settled before the page is hidden.
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureThatSlidesItsPageOffAndSoHidesItGoesToIt() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Veiled page") }
			await(scenario, "Pages: $pages", veiled = "Veiled page: open")
			EdgeFinger(scenario, fromRight = false).use { finger ->
				finger.moveTo(1 / 3f)
				await("the veiled page to follow the finger") { (veiledSlid(scenario) ?: 0f) > 0 }
			}
			await(scenario, "Pages: $pages", "Last back: veiled page settled")
		}
	}

	@Test
	fun aPageThatAValueHidesTakesNoBack() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			openVeiledPageAndVeil(scenario)

			back()
			awaitLeft(scenario)
		}
	}

	@Test
	fun aPageThatAValueShowsTakesBack() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			openVeiledPageAndVeil(scenario)
			// A batch while the page is hidden leaves back to Android.
			scenario.onActivity { click(it, "Hidden page") }
			await(scenario, "Pages: 0", hidden = "Hidden page: open", veiled = "Veiled page: open")
			scenario.onActivity { click(it, "Unveil") }
			awaitShown(scenario, VEILED_TEXT, shown = true)

			back()
			await(scenario, "Pages: 0", "Last back: veiled page at once", hidden = "Hidden page: open")
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureThatSlidesTheCardOffSaysItSettledItAtTheNumberTheAppHasThoughNothingObservesIt() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			for (fromRight in listOf(false, true)) {
				val side = if (fromRight) -1 else 1
				val (width, drawn) = openCard(scenario, pages)
				await("the card to slide in") { onActivity(scenario) { drawn.last() } == 0f }
				EdgeFinger(scenario, fromRight).use { finger ->
					finger.moveTo(1 / 3f)
					awaitFollowed(scenario, drawn, side)
				}
				await(scenario, "Pages: $pages", "Last back: card settled at ${if (fromRight) "-1.00" else "1.00"}")
				val last = onActivity(scenario) { drawn.filterNotNull().last() }
				assertEquals("the card was all the way off the side the gesture came from as back closed it", side * width, last, 1f)
			}
		}
	}

	@Test
	fun theBackKeySlidesTheCardOffAndThenClosesIt() = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			val (width, drawn) = openCard(scenario, pages)
			await("the card to slide in") { onActivity(scenario) { drawn.last() } == 0f }
			back()
			await(scenario, "Pages: $pages", "Last back: card at once")
			val last = onActivity(scenario) { drawn.filterNotNull().last() }
			assertEquals("the app slid the card all the way off to the right before it closed it", width, last, 1f)
		}
	}

	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
	@EmulatorOnly(Needs.BACK_GESTURE)
	@Test
	fun aBackGestureThatStartsWhileTheCardSlidesInMovesNothingAndTheAppSlidesTheCardOff() = byGestures { scenario ->
		withAnimators(scenario) {
			val pages = reset(scenario)
			val (width, drawn) = openCard(scenario, pages)
			EdgeFinger(scenario, fromRight = true).use { finger ->
				finger.moveTo(1 / 3f)
				// The gesture started while the card slid in, so it does not move the card, which slides in all the way
				// under the held finger.
				await("the card to slide in under the held finger") { onActivity(scenario) { drawn.last() } == 0f }
			}
			await(scenario, "Pages: $pages", "Last back: card gesture")
			val positions = onActivity(scenario) { drawn.filterNotNull() }
			assertTrue("the gesture from the right never moved the card left: $positions", positions.all { it >= 0f })
			assertEquals("the app slid the card all the way off to the right before it closed it", width, positions.last(), 1f)
		}
	}

	@Test
	fun theBackKeyClosesTheSheetWithNoSlide() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			val (_, drawn) = openSheet(scenario, pages)
			back()
			await(scenario, "Pages: $pages", "Last back: sheet at once")
			assertEquals("the sheet stood still", listOf(0f), onActivity(scenario) { drawn.filterNotNull().distinct() })
		}
	}

	@Test
	fun aHiddenPageTakesNoBack() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Hidden page") }
			await(scenario, "Pages: ${pages + 1}", hidden = "Hidden page: open")

			back()
			await(scenario, "Pages: $pages", "Last back: page ${pages + 1} at once", hidden = "Hidden page: open")
		}
	}

	@Test
	fun backGoesToTheRowGivenItsHandlerLastThoughTheListHoldsItOutOfSight() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			// The app keeps what took the last back from one test's activity to the next, so a page
			// takes one first.
			scenario.onActivity { click(it, "Open page") }
			await(scenario, "Pages: ${pages + 1}")
			back()
			await(scenario, "Pages: $pages", "Last back: page ${pages + 1} at once")

			// The list asks the app for the rows in sight and as many again past them, and holds those
			// too. The example's rows are tall enough that the list has all of them once it shows any.
			// A row out of sight is not hidden, so back goes to the last of them, whose handler came
			// last.
			scenario.onActivity { click(it, "Row list") }
			texts(scenario) { texts -> texts.any { it.text == "Row 0" } }
			back()
			val texts = texts(scenario) { it.size >= LINES && it[LAST_BACK].text.startsWith("Last back: Row ") }
			val row = texts[LAST_BACK].text.removePrefix("Last back: ").removeSuffix(" at once")
			assertTrue("back went to $row, which is in sight", texts.none { it.text == row })
		}
	}

	@Test
	fun withNoHandlerShownBackLeavesTheActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			var pages = reset(scenario) + 1
			// A page opened and closed and a guard turned on and off in this activity take back from
			// Android and give it back.
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Guard") }
			await(scenario, "Pages: $pages", guard = "Guard: on")
			scenario.onActivity { click(it, "Guard") }
			await(scenario, "Pages: $pages")
			while (pages > 0) {
				back()
				pages -= 1
				await(scenario, "Pages: $pages")
			}
			// The list's rows come in a batch of their own once the list is laid out, and only a
			// later layout puts them in its slots.
			scenario.onActivity { click(it, "Hidden page") }
			texts(scenario) { texts -> texts.any { it.text == "Hidden row 1" } }

			back()
			awaitLeft(scenario)
		}
	}

	@Test
	fun backLeavesAnActivityWhoseAppASecondActivityTookOnceTheSecondHasClosed() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			openAndCloseASecondActivity(scenario)
			await("the first activity to have the window's focus") { onActivity(scenario) { it.hasWindowFocus() } }

			back()
			awaitLeft(scenario)
		}
	}

	@Test
	fun anActivityWhoseAppASecondActivityTookShowsItAgainOnceTheSecondHasClosed() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			openAndCloseASecondActivity(scenario)
			await(scenario, "Pages: 0")
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun anActivityWhoseAppASecondActivityInAnotherTaskTookShowsItAgainWhenItsTaskComesBackAfterTheSecondStopped() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			closeEveryPage(scenario)
			val task = onActivity(scenario) { it.taskId }
			val tasks = instrumentation.targetContext.getSystemService(ActivityManager::class.java)
			// Android 10 takes a task out of the recent tasks, and so out of appTasks, as another task of its affinity starts.
			val first = tasks.appTasks.single { it.taskInfo?.taskId == task }
			val cover = Intent(instrumentation.context, Cover::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
			var covered = false
			scenario.onActivity {
				val second = Intent(it, GpuiActivity::class.java)
				it.startActivity(second.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_MULTIPLE_TASK))
			}
			try {
				awaitState(scenario, Lifecycle.State.CREATED)
				await("the second activity to have the window's focus") { now { it.hasWindowFocus() } }
				val second = now { it }
				// Going Home would stop it too, but Android 10 drops a move of a task to the front for 5 s after Home.
				instrumentation.context.startActivity(cover)
				covered = true
				awaitStage(second, Stage.STOPPED)

				first.moveToFront()
				await(scenario, "Pages: 0")
			} finally {
				for (other in tasks.appTasks) if (other.taskInfo?.let { it.taskId != task } == true) other.finishAndRemoveTask()
				if (covered) instrumentation.context.startActivity(cover.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP))
			}
		}
	}

	@Test
	fun theGuardAsksBeforeItFinishesTheActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Guard") }
			await(scenario, "Pages: ${pages + 1}", guard = "Guard: on")

			back()
			await(scenario, "Pages: ${pages + 1}", "Last back: guard at once", "Guard: back again leaves")
			back()
			awaitState(scenario, Lifecycle.State.DESTROYED)
		}
	}

	@Test
	fun aRecreatedActivityKeepsTheOrderOfTheBackHandlers() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val pages = reset(scenario)
			scenario.onActivity { click(it, "Open page") }
			scenario.onActivity { click(it, "Guard") }
			await(scenario, "Pages: ${pages + 1}", guard = "Guard: on")

			scenario.recreate()
			await(scenario, "Pages: ${pages + 1}", guard = "Guard: on")
			back()
			await(scenario, "Pages: ${pages + 1}", "Last back: guard at once", "Guard: back again leaves")
		}
	}

	private fun back() {
		instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
	}

	private fun openAndCloseASecondActivity(scenario: ActivityScenario<GpuiActivity>) {
		closeEveryPage(scenario)
		scenario.onActivity { it.startActivity(Intent(it, GpuiActivity::class.java)) }
		awaitState(scenario, Lifecycle.State.CREATED)
		await("the second activity to have the window's focus") { now { it.hasWindowFocus() } }
		back()
		awaitState(scenario, Lifecycle.State.RESUMED)
	}

	private fun openSheet(scenario: ActivityScenario<GpuiActivity>, pages: Int): Pair<Float, List<Float?>> {
		scenario.onActivity { click(it, "Sheet") }
		await(scenario, "Pages: $pages", sheet = "Sheet: open")
		return drawn(scenario, SHEET_TEXT)
	}

	private fun openCard(scenario: ActivityScenario<GpuiActivity>, pages: Int): Pair<Float, List<Float?>> {
		scenario.onActivity { click(it, "Card") }
		await(scenario, "Pages: $pages", card = "Card: open")
		return drawn(scenario, CARD_TEXT)
	}

	private fun drawn(scenario: ActivityScenario<GpuiActivity>, text: String): Pair<Float, List<Float?>> {
		val drawn = ArrayList<Float?>()
		val width = onActivity(scenario) { activity ->
			val element = element(activity, text)
			drawn.add(element.translationX)
			activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
				drawn.add(elementOrNull(activity, text)?.translationX)
				true
			}
			element.width.toFloat()
		}
		return width to drawn
	}

	private fun slideOff(scenario: ActivityScenario<GpuiActivity>, pages: Int, width: Float, drawn: List<Float?>, fromRight: Boolean) {
		val side = if (fromRight) -1 else 1
		EdgeFinger(scenario, fromRight).use { finger ->
			finger.moveTo(1 / 3f)
			awaitFollowed(scenario, drawn, side)
		}
		await(scenario, "Pages: $pages", "Last back: sheet settled")
		val last = onActivity(scenario) { drawn.filterNotNull().last() }
		assertEquals("the sheet was all the way off the side the gesture came from as back closed it", side * width, last, 1f)
	}

	private fun awaitFollowed(scenario: ActivityScenario<GpuiActivity>, drawn: List<Float?>, side: Int) {
		await("what the gesture slides to follow the finger") { (onActivity(scenario) { drawn.lastOrNull() } ?: 0f) * side > 0 }
	}

	private fun closeEveryPage(scenario: ActivityScenario<GpuiActivity>) {
		var pages = reset(scenario)
		while (pages > 0) {
			back()
			pages -= 1
			await(scenario, "Pages: $pages")
		}
	}

	private fun openVeiledPageAlone(scenario: ActivityScenario<GpuiActivity>) {
		closeEveryPage(scenario)
		scenario.onActivity { click(it, "Veiled page") }
		await(scenario, "Pages: 0", veiled = "Veiled page: open")
	}

	private fun openVeiledPageAndVeil(scenario: ActivityScenario<GpuiActivity>) {
		openVeiledPageAlone(scenario)
		scenario.onActivity { click(it, "Veil") }
		awaitShown(scenario, VEILED_TEXT, shown = false)
	}

	private fun veiledSlid(scenario: ActivityScenario<GpuiActivity>): Float? =
		onActivity(scenario) { elementOrNull(it, VEILED_TEXT)?.translationX }

	private fun awaitShown(scenario: ActivityScenario<GpuiActivity>, label: String, shown: Boolean) {
		await("$label to be ${if (shown) "shown" else "hidden"}") { onActivity(scenario) { element(it, label).isShown } == shown }
	}

	private fun lastBack(scenario: ActivityScenario<GpuiActivity>): String = texts(scenario) { it.size >= LINES }[LAST_BACK].text

	private fun reset(scenario: ActivityScenario<GpuiActivity>): Int {
		val texts = texts(scenario) { it.size >= LINES }
		if (texts[GUARD].text != "Guard: off") scenario.onActivity { click(it, "Guard") }
		if (texts[HIDDEN].text != "Hidden page: closed") scenario.onActivity { click(it, "Hidden page") }
		if (texts[ROW_LIST].text != "Row list: closed") scenario.onActivity { click(it, "Row list") }
		if (texts[SHEET].text != "Sheet: closed") scenario.onActivity { click(it, "Sheet") }
		if (texts[VEILED].text != "Veiled page: closed") scenario.onActivity { click(it, "Veiled page") }
		if (texts[CARD].text != "Card: closed") scenario.onActivity { click(it, "Card") }
		val lines = texts(scenario) {
			it.size >= LINES &&
				it[GUARD].text == "Guard: off" &&
				it[HIDDEN].text == "Hidden page: closed" &&
				it[ROW_LIST].text == "Row list: closed" &&
				it[SHEET].text == "Sheet: closed" &&
				it[VEILED].text == "Veiled page: closed" &&
				it[CARD].text == "Card: closed"
		}
		return lines[PAGES].text.removePrefix("Pages: ").toInt()
	}

	private fun await(
		scenario: ActivityScenario<GpuiActivity>,
		pages: String,
		lastBack: String? = null,
		guard: String = "Guard: off",
		hidden: String = "Hidden page: closed",
		sheet: String = "Sheet: closed",
		veiled: String = "Veiled page: closed",
		card: String = "Card: closed",
	) {
		texts(scenario) {
			it.size >= LINES &&
				it[PAGES].text == pages &&
				(lastBack == null || it[LAST_BACK].text == lastBack) &&
				it[GUARD].text == guard &&
				it[HIDDEN].text == hidden &&
				it[SHEET].text == sheet &&
				it[VEILED].text == veiled &&
				it[CARD].text == card
		}
	}

	private fun awaitLeft(scenario: ActivityScenario<GpuiActivity>) {
		await("the activity to leave the front") { !scenario.state.isAtLeast(Lifecycle.State.RESUMED) }
	}

	private fun awaitState(scenario: ActivityScenario<GpuiActivity>, state: Lifecycle.State) {
		await("the activity to be $state, where it is ${scenario.state}") { scenario.state == state }
	}

	private companion object {
		const val LINES = 9
		const val PAGES = 0
		const val LAST_BACK = 1
		const val GUARD = 2
		const val HIDDEN = 3
		const val ROW_LIST = 4
		const val SHEET = 5
		const val SLID = 6
		const val VEILED = 7
		const val CARD = 8

		const val SHEET_TEXT = "Sheet that back slides off"

		const val VEILED_TEXT = "Page behind the veil"

		const val CARD_TEXT = "Card that slides in"

		const val SLOW = 10
	}
}
