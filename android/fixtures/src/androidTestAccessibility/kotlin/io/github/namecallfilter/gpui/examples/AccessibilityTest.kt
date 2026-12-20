package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityNodeInfo.RangeInfo
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ScrollView
import android.widget.SeekBar
import androidx.core.view.accessibility.AccessibilityEventCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AccessibilityTest {
	@Test
	fun theCheckboxTellsItsStateAndAServicesClickChecksIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startUnchecked(scenario)
			val unchecked = onActivity(scenario) { element(it, "Remember me").createAccessibilityNodeInfo() }
			assertEquals(CheckBox::class.java.name, unchecked.className)
			assertTrue(unchecked.isCheckable)
			assertFalse(isChecked(unchecked))

			scenario.onActivity { click(it, "Remember me") }
			shown(scenario, "Status: Remember me on")
			assertTrue(isChecked(onActivity(scenario) { element(it, "Remember me").createAccessibilityNodeInfo() }))
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun turningTheLastNotificationOffTellsServicesThatTheCheckboxForAllOfThemChanged() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startNotificationsOn(scenario)
			scenario.onActivity { click(it, "Email") }
			shown(scenario, "Status: Email off")
			servicesOn(scenario)
			// Android tells services of a change up to a tenth of a second late, so this waits until it
			// has told them of the last one.
			automation.waitForIdle(500, 5_000)

			// Android itself tells services that a view changed when its frame or its background does,
			// and those of Notifications do not change: it goes from checked in part to unchecked.
			automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Push") } },
				{ event ->
					val source = event.source
					event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
						source != null && holds(source, "Notifications")
				},
				5_000,
			)
		}
	}

	@Test
	fun theNotificationsTellWhetherAllSomeOrNoneOfThemAreOn() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startNotificationsOn(scenario)
			scenario.onActivity { click(it, "Email") }
			shown(scenario, "Status: Email off")
			val some = onActivity(scenario) { element(it, "Notifications").createAccessibilityNodeInfo() }
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				assertEquals(AccessibilityNodeInfo.CHECKED_STATE_PARTIAL, some.checked)
			} else {
				assertFalse(isChecked(some))
			}
			assertEquals("Partially checked", stateDescription(some))

			scenario.onActivity { click(it, "Notifications") }
			shown(scenario, "Status: Notifications on")
			assertTrue(isChecked(onActivity(scenario) { element(it, "Notifications").createAccessibilityNodeInfo() }))
			assertTrue(isChecked(onActivity(scenario) { element(it, "Email").createAccessibilityNodeInfo() }))

			scenario.onActivity { click(it, "Notifications") }
			shown(scenario, "Status: Notifications off")
			val none = onActivity(scenario) { element(it, "Notifications").createAccessibilityNodeInfo() }
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				assertEquals(AccessibilityNodeInfo.CHECKED_STATE_FALSE, none.checked)
			} else {
				assertFalse(isChecked(none))
			}
			assertEquals(null, stateDescription(none))
			assertFalse(isChecked(onActivity(scenario) { element(it, "Email").createAccessibilityNodeInfo() }))
		}
	}

	@Test
	fun theSliderTellsItsRangeAndAServiceSetsItsValueInTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startAtHalf(scenario)
			val slider = onActivity(scenario) { volume(it).createAccessibilityNodeInfo() }
			assertEquals(SeekBar::class.java.name, slider.className)
			assertRange(50f, slider)
			assertTrue(AccessibilityAction.ACTION_SET_PROGRESS in slider.actionList)

			assertTrue(onActivity(scenario) { setValue(volume(it), 72.4f) })
			// The app rounds what it is given.
			shown(scenario, "Volume: 72")
			assertRange(72f, onActivity(scenario) { volume(it).createAccessibilityNodeInfo() })
		}
	}

	@Test
	fun aServiceStepsTheSliderAndIsOfferedNoStepPastItsEnd() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startAtHalf(scenario)
			assertTrue(onActivity(scenario) { volume(it).performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, null) })
			shown(scenario, "Volume: 55")
			repeat(2) {
				assertTrue(onActivity(scenario) { volume(it).performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD, null) })
			}
			shown(scenario, "Volume: 45")

			// What is not a value is refused.
			assertFalse(onActivity(scenario) { setValue(volume(it), Float.NaN) })
			val set = AccessibilityAction.ACTION_SET_PROGRESS.id
			assertFalse(onActivity(scenario) { volume(it).performAccessibilityAction(set, null) })
			val notAFloat = Bundle()
			notAFloat.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, 80)
			assertFalse(onActivity(scenario) { volume(it).performAccessibilityAction(set, notAFloat) })

			// A value past the end is set as the end.
			assertTrue(onActivity(scenario) { setValue(volume(it), 250f) })
			shown(scenario, "Volume: 100")
			val atEnd = onActivity(scenario) { volume(it).createAccessibilityNodeInfo() }
			assertFalse(AccessibilityAction.ACTION_SCROLL_FORWARD in atEnd.actionList)
			assertTrue(AccessibilityAction.ACTION_SCROLL_BACKWARD in atEnd.actionList)
			assertFalse(onActivity(scenario) { volume(it).performAccessibilityAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, null) })
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun theSliderIsToldAsMutedOrFullAtItsEndsAndServicesAreToldOfEachChange() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startAtHalf(scenario)
			assertEquals(null, onActivity(scenario) { stateDescription(volume(it)) })
			servicesOn(scenario)
			automation.waitForIdle(500, 5_000)

			for ((value, level) in listOf(0f to "Muted", 100f to "Full", 50f to null)) {
				automation.executeAndWaitForEvent(
					{ scenario.onActivity { assertTrue(setValue(volume(it), value)) } },
					// The text in the slider changes too, and a change that Android merged with it would come from
					// the views around the slider.
					{ event ->
						event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
							event.contentChangeTypes == AccessibilityEventCompat.CONTENT_CHANGE_TYPE_STATE_DESCRIPTION &&
							event.source?.contentDescription?.toString() == "Volume"
					},
					5_000,
				)
				assertEquals(level, onActivity(scenario) { stateDescription(volume(it)) })
			}
		}
	}

	@Test
	fun aLineGivenOnlyAStateDescriptionTellsItAndIsOneStopForAScreenReader() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Settings")
			assertEquals("Almost full", onActivity(scenario) { stateDescription(element(it, "Storage")) })
			assertTrue(onActivity(scenario) { element(it, "Storage").createAccessibilityNodeInfo().isScreenReaderFocusable })
		}
	}

	@Test
	fun aSliderThatScrollsIsOfferedStepsOfItsRangeInPlaceOfScrollsForwardAndBackward() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startSizeSlider(scenario)
			assertTrue(onActivity(scenario) { setValue(textSize(it), 24f) })
			shown(scenario, "Status: Text size 24")
			scenario.onActivity { textSize(it).scrollTo(0, 0) }
			val atLargest = onActivity(scenario) { textSize(it).createAccessibilityNodeInfo() }
			assertEquals(SeekBar::class.java.name, atLargest.className)
			assertEquals(
				setOf(AccessibilityAction.ACTION_SET_PROGRESS, AccessibilityAction.ACTION_SCROLL_BACKWARD, AccessibilityAction.ACTION_SCROLL_DOWN),
				moves(atLargest),
			)

			assertTrue(onActivity(scenario) { setValue(textSize(it), 12f) })
			shown(scenario, "Status: Text size 12")
			scenario.onActivity { textSize(it).run { scrollTo(0, getChildAt(0).height) } }
			val atSmallest = onActivity(scenario) { textSize(it).createAccessibilityNodeInfo() }
			assertEquals(
				setOf(AccessibilityAction.ACTION_SET_PROGRESS, AccessibilityAction.ACTION_SCROLL_FORWARD, AccessibilityAction.ACTION_SCROLL_UP),
				moves(atSmallest),
			)
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aServiceScrollsASliderThatScrollsDownAndIsToldHowFarItScrolls() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startSizeSlider(scenario)
			startCollapsed(scenario)
			val range = onActivity(scenario) { activity ->
				textSize(activity).run {
					scrollTo(0, getChildAt(0).height)
					scrollY
				}
			}
			servicesOn(scenario)
			automation.waitForIdle(500, 5_000)

			val scrolled = automation.executeAndWaitForEvent(
				{ scenario.onActivity { scrollFromItsTop(textSize(it), AccessibilityAction.ACTION_SCROLL_DOWN.id) } },
				{ event ->
					event.eventType == AccessibilityEvent.TYPE_VIEW_SCROLLED &&
						event.source?.contentDescription?.toString() == "Text size"
				},
				5_000,
			)
			assertEquals(listOf(true, range), listOf(scrolled.isScrollable, scrolled.maxScrollY))
		}
	}

	@Test
	fun theSampleThatIsNoLongerASliderIsToldAsABoxThatScrollsAndAServiceScrollsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startSizeSlider(scenario)
			startCollapsed(scenario)
			setCheckbox(scenario, "Size slider", false, "Size slider")
			val info = onActivity(scenario) { sample(it).run { scrollTo(0, 0); createAccessibilityNodeInfo() } }
			assertEquals(ScrollView::class.java.name, info.className)
			assertTrue(info.isScrollable)
			assertEquals(setOf(AccessibilityAction.ACTION_SCROLL_FORWARD, AccessibilityAction.ACTION_SCROLL_DOWN), moves(info))
			scenario.onActivity { scrollFromItsTop(sample(it), AccessibilityNodeInfo.ACTION_SCROLL_FORWARD) }
		}
	}

	@Test
	fun theSectionTellsWhetherItIsExpandedAndAServiceExpandsIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startCollapsed(scenario)
			val collapsed = onActivity(scenario) { element(it, "Advanced").createAccessibilityNodeInfo() }
			assertTrue(AccessibilityAction.ACTION_EXPAND in collapsed.actionList)
			assertFalse(AccessibilityAction.ACTION_COLLAPSE in collapsed.actionList)
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				assertEquals(AccessibilityNodeInfo.EXPANDED_STATE_COLLAPSED, collapsed.expandedState)
			}
			assertFalse(onActivity(scenario) { element(it, "Advanced").performAccessibilityAction(AccessibilityNodeInfo.ACTION_COLLAPSE, null) })

			assertTrue(onActivity(scenario) { element(it, "Advanced").performAccessibilityAction(AccessibilityNodeInfo.ACTION_EXPAND, null) })
			shown(scenario, "Developer options")
			val expanded = onActivity(scenario) { element(it, "Advanced").createAccessibilityNodeInfo() }
			assertTrue(AccessibilityAction.ACTION_COLLAPSE in expanded.actionList)
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				assertEquals(AccessibilityNodeInfo.EXPANDED_STATE_FULL, expanded.expandedState)
			}
			assertFalse(onActivity(scenario) { element(it, "Advanced").performAccessibilityAction(AccessibilityNodeInfo.ACTION_EXPAND, null) })
		}
	}

	@Test
	fun theSectionsClickIsLabelledWithWhatItDoesWhichChangesAsItExpands() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startCollapsed(scenario)
			assertEquals("Show developer options", onActivity(scenario) { clickLabel(element(it, "Advanced")) })

			scenario.onActivity { click(it, "Advanced") }
			shown(scenario, "Developer options")
			assertEquals("Hide developer options", onActivity(scenario) { clickLabel(element(it, "Advanced")) })
		}
	}

	@Test
	fun theHeadingTheDisabledButtonAndTheChosenUnitTellWhatTheyAre() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startMetric(scenario)
			val heading = onActivity(scenario) { element(it, "Settings").createAccessibilityNodeInfo() }
			assertTrue(heading.isHeading)
			// A screen reader stops at the heading and the button, which are neither clickable nor
			// labelled, and not only at their texts.
			assertTrue(heading.isScreenReaderFocusable)
			val delete = onActivity(scenario) { element(it, "Delete account").createAccessibilityNodeInfo() }
			assertTrue(delete.isScreenReaderFocusable)
			assertEquals(Button::class.java.name, delete.className)
			assertFalse(delete.isEnabled)
			// It cannot be clicked, so a service is not offered to expand it.
			assertFalse(AccessibilityAction.ACTION_EXPAND in delete.actionList)
			assertEquals(listOf(true, false), onActivity(scenario) { units(it) })

			scenario.onActivity { click(it, "Imperial") }
			shown(scenario, "Status: Units Imperial")
			assertEquals(listOf(false, true), onActivity(scenario) { units(it) })
			// A unit that is no longer chosen can still be, so it is still checkable and describes itself.
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, onActivity(scenario) { element(it, "Metric").importantForAccessibility })
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, onActivity(scenario) { element(it, "Imperial").importantForAccessibility })
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aUnitThatBecomesChosenTellsServicesItsNewState() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startMetric(scenario)
			servicesOn(scenario)
			automation.waitForIdle(500, 5_000)

			automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Imperial") } },
				{ event ->
					val source = event.source
					event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
						event.contentChangeTypes == AccessibilityEventCompat.CONTENT_CHANGE_TYPE_STATE_DESCRIPTION &&
						source != null && shows(source, "Imperial")
				},
				5_000,
			)
		}
	}

	@EmulatorOnly(Needs.APP_LOCALE)
	@Test
	@SdkSuppress(minSdkVersion = Build.VERSION_CODES.TIRAMISU)
	fun whatTheHostSaysOfItsOwnIsInTheLocaleThatTheAppIsShownIn() {
		setAppLocale("ar")
		try {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				startMetric(scenario)
				assertEquals("محدّد", onActivity(scenario) { stateDescription(element(it, "Metric")) })
				assertEquals("غير محدّد", onActivity(scenario) { stateDescription(element(it, "Imperial")) })
			}
		} finally {
			setAppLocale("")
		}
	}

	@Test
	fun theChosenTabIsSelectedAndOffersNoClickWhereTheOtherOffersOne() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startGeneral(scenario)
			assertTabs(scenario, chosen = "General", other = "Privacy")

			assertTrue(onActivity(scenario) { element(it, "Privacy").performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null) })
			shown(scenario, "Status: Tab Privacy")
			assertTabs(scenario, chosen = "Privacy", other = "General")
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aTabThatBecomesChosenTellsServicesItWasSelected() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startGeneral(scenario)
			servicesOn(scenario)
			automation.waitForIdle(500, 5_000)

			automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Privacy") } },
				{ event ->
					val source = event.source
					event.eventType == AccessibilityEvent.TYPE_VIEW_SELECTED && source != null && shows(source, "Privacy")
				},
				5_000,
			)
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun theStatusLineIsALiveRegionThatTellsServicesWhenItsTextChanges() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startUnchecked(scenario)
			val status = onActivity(scenario) { element(it, "Status: Remember me off") }
			assertEquals(View.ACCESSIBILITY_LIVE_REGION_POLITE, onActivity(scenario) { status.accessibilityLiveRegion })
			servicesOn(scenario)

			val event = automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Remember me") } },
				{ event ->
					val source = event.source
					event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
						source != null &&
						source.childCount == 1 &&
						source.getChild(0)?.text?.toString() == "Status: Remember me on"
				},
				5_000,
			)
			assertTrue(event.contentChangeTypes and AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE != 0)
		}
	}

	@Test
	fun anEventFromATextInTheStatusLineHasNoDescriptionThatWouldTellItsWordsAgain() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startUnchecked(scenario)
			val (described, event) = onActivity(scenario) { activity ->
				val text = textNode(activity, "Status: Remember me off")
				@Suppress("DEPRECATION") // Its replacement, a constructor, came in API 30.
				val event = AccessibilityEvent.obtain(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
				(text.view ?: text.host).onInitializeAccessibilityEvent(event)
				text.label to event.contentDescription
			}
			assertEquals("Status: Remember me off", described)
			assertNull(event)
		}
	}

	@Test
	fun theLabelOfABoxIsToldForItAndEachTextInItIsToldByItsWords() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startSizeSlider(scenario)
			val (box, text) = onActivity(scenario) { activity ->
				val box = textSize(activity)
				val text = checkNotNull(textNodeOrNull(activity, "Sample line 1")?.accessibilityNodeInfo()) { "the box shows no sample" }
				box.createAccessibilityNodeInfo() to text
			}
			assertEquals(listOf("Text size", null), listOf(box.contentDescription?.toString(), box.text?.toString()))
			assertEquals(listOf(null, "Sample line 1"), listOf(text.contentDescription?.toString(), text.text?.toString()))
		}
	}

	@Test
	fun theNameInputsNodeTextIsWhatItHoldsAndItsLabelIsToldBesideIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "")
			val empty = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			assertEquals(
				listOf("", "Name, First and last", "false", null, null),
				listOf(
					empty.text?.toString(),
					empty.hintText?.toString(),
					empty.isShowingHintText.toString(),
					empty.tooltipText?.toString(),
					empty.contentDescription?.toString(),
				),
			)

			startName(scenario, required = false, name = "Ada")
			val typed = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			assertEquals(
				listOf("Ada", "Name", null),
				listOf(typed.text?.toString(), typed.tooltipText?.toString(), typed.contentDescription?.toString()),
			)
			assertFalse(typed.isContentInvalid)
			assertEquals(listOf(null, null), onActivity(scenario) { listOf(nameInput(it).tooltipText, nameInput(it).contentDescription) })
		}
	}

	@Test
	fun aServiceSelectsAllOfALabelledInputMovesToItsEndAndInsertsByItsNodeText() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Augusta Ada King")
			// A screen reader selects all, moves to the end and inserts by the length and the text of the node.
			val text = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo().text.toString() }
			assertTrue(onActivity(scenario) { select(nameInput(it), 0, text.length) })
			assertEquals(listOf(0, 16), onActivity(scenario) { listOf(nameInput(it).selectionStart, nameInput(it).selectionEnd) })
			assertTrue(onActivity(scenario) { select(nameInput(it), text.length, text.length) })
			assertEquals(listOf(16, 16), onActivity(scenario) { listOf(nameInput(it).selectionStart, nameInput(it).selectionEnd) })

			val arguments = Bundle()
			arguments.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, "$text Byron")
			assertTrue(onActivity(scenario) { nameInput(it).performAccessibilityAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments) })
			assertEquals("Augusta Ada King Byron", onActivity(scenario) { nameInput(it).text.toString() })
			// The app hears the name, which is now too long.
			await("the app to hear the name") {
				val input = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
				input.text?.toString() == "Augusta Ada King Byron" && input.isContentInvalid
			}
		}
	}

	@Test
	fun aLongPressOnALabelledInputShowsNoTooltip() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada")
			// The first letter of the name, which a long press selects the word of.
			val letter = firstLetter(scenario)
			val down = SystemClock.uptimeMillis()
			touch(letter, MotionEvent.ACTION_DOWN, down)
			// A long press shows a view's tooltip if it has one, and selects the word under the finger if not.
			// Android titles a tooltip's window Tooltip.
			var windows = ""
			await("a long press") {
				windows = shell("dumpsys window windows")
				" Tooltip}" in windows || onActivity(scenario) { nameInput(it).hasSelection() }
			}
			touch(letter, MotionEvent.ACTION_UP, down)

			assertFalse("a tooltip shows", " Tooltip}" in windows)
			assertTrue("the long press selected nothing", onActivity(scenario) { nameInput(it).hasSelection() })
		}
	}

	// TalkBack reads an input focus event by its content description, or by its text if it has none, and not by the node.

	@Test
	fun anEmptyNameInputThatTheAppFocusesTellsItsLabelAndHintAsItTakesFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "")
			assertEquals(Told(listOf("Name, First and last"), null), toldAsTheAppFocuses(scenario))
		}
	}

	@Test
	fun anEmptyNameInputThatATapFocusesTellsItsLabelAndHintAsItTakesFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "")
			val point = firstLetter(scenario)
			val told = told(scenario, AccessibilityEvent.TYPE_VIEW_FOCUSED) {
				val down = SystemClock.uptimeMillis()
				touch(point, MotionEvent.ACTION_DOWN, down)
				touch(point, MotionEvent.ACTION_UP, down)
			}
			assertEquals(Told(listOf("Name, First and last"), null), told)
		}
	}

	@Test
	fun aNameInputWithTextThatTheAppFocusesTellsItsTextAndLabelAsItTakesFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada")
			assertEquals(Told(listOf("Ada"), "Ada, Name"), toldAsTheAppFocuses(scenario))
		}
	}

	@Test
	fun aHiddenNameThatTheAppFocusesTellsItsLabelAndNotItsTextAsItTakesFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada", hidden = true)
			val told = toldAsTheAppFocuses(scenario)
			assertEquals("Name", told.description)
			assertFalse("the event tells the name in ${told.text}", told.text.any { it.contains("Ada") })
		}
	}

	@Test
	fun anUnlabelledNameInputWithTextTellsItsTextAloneAsItTakesFocus() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// A name this long is not valid, so the input tells that, and has its own node, without a label.
			startName(scenario, required = false, name = "Augusta Ada King Byron", labelled = false)
			assertEquals(Told(listOf("Augusta Ada King Byron"), null), toldAsTheAppFocuses(scenario))
		}
	}

	@Test
	fun theFocusEventOfAViewAroundALabelledPasswordGetsNeitherItsCharactersNorADescriptionFromIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada", hidden = true)
			val told = toldAround(scenario)
			assertEquals(null, told.description)
			assertEquals("Around", told.text.first())
			assertFalse("the event tells the name in ${told.text}", told.text.any { it.contains("Ada") })
		}
	}

	@Test
	fun theFocusEventOfAViewAroundAnEmptyLabelledInputKeepsItsOwnTextAndGetsTheLabelAndHint() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "")
			val told = toldAround(scenario)
			assertEquals(null, told.description)
			assertEquals("Around", told.text.first())
			assertTrue("the event tells no label in ${told.text}", "Name, First and last" in told.text)
		}
	}

	@Test
	fun aSelectionInANameInputWithTextIsToldWithoutItsLabel() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada")
			val told = told(scenario, AccessibilityEvent.TYPE_VIEW_TEXT_SELECTION_CHANGED) {
				check(onActivity(scenario) { select(nameInput(it), 0, 3) }) { "the input took no selection" }
			}
			assertEquals(Told(listOf("Ada"), null), told)
		}
	}

	@Test
	fun aHiddenNameIsKnownByItsLabelAndItsTextIsNotTold() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada", hidden = true)
			val input = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			assertTrue(input.isPassword)
			assertEquals("Name", input.contentDescription?.toString())
			assertFalse("the node tells the name in ${input.text}", input.text?.contains("Ada") == true)
			assertFalse("the node tells the label in ${input.text}", input.text?.contains("Name") == true)
			assertEquals(null, onActivity(scenario) { nameInput(it).contentDescription })
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aChangeOfOnlyTheNameInputsLabelIsToldToServices() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada")
			servicesOn(scenario)
			// Android holds a change back for a moment and gives the views that change meanwhile one source,
			// the view that holds them all, so the change of the typed text is let go first. The checkbox
			// beside the input changes too, and a change of its own would have only the checkbox as its source.
			automation.waitForIdle(500, 10_000)

			automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Require name") } },
				{ event ->
					val source = event.source
					event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
						source != null &&
						tooltipped(source, "Name (required)")
				},
				5_000,
			)
			assertFalse(onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo().isContentInvalid })
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun aRequiredNameThatIsEmptiedIsInErrorAndTheInputTellsServicesSoItself() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = true, name = "Ada")
			servicesOn(scenario)

			val event = automation.executeAndWaitForEvent(
				{ scenario.onActivity { nameInput(it).setText("") } },
				{ event ->
					event.eventType == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED &&
						event.contentChangeTypes and AccessibilityEventCompat.CONTENT_CHANGE_TYPE_ERROR != 0
				},
				5_000,
			)
			// The input sends the change itself. Merged with other changes, its source could be a view around the input,
			// and a service reads the error of the source, which that view has none of.
			assertEquals(
				AccessibilityEventCompat.CONTENT_CHANGE_TYPE_ERROR or AccessibilityEventCompat.CONTENT_CHANGE_TYPE_CONTENT_INVALID,
				event.contentChangeTypes,
			)
			assertEquals("Name (required), First and last", event.source?.hintText?.toString())
			val input = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			assertTrue(input.isContentInvalid)
			assertEquals("Enter a name", input.error?.toString())
		}
	}

	@Test
	fun aNameTooLongIsNotValidAndTellsTheHostsOwnErrorAsTheAppGivesNone() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startName(scenario, required = false, name = "Ada Augusta King, Countess of Lovelace")
			val input = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			assertTrue(input.isContentInvalid)
			assertEquals("Invalid input", input.error?.toString())
		}
	}

	@Test
	fun theSyncLineTellsItsOwnStateInPlaceOfTheHosts() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Sync")
			assertEquals("Syncing photos", onActivity(scenario) { stateDescription(element(it, "Sync")) })
		}
	}

	@Test
	fun theBackupLineThatTellsOnlyAnErrorIsOneStopThatServicesReadItsErrorAt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Backup")
			val line = onActivity(scenario) { element(it, "Backup") }
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, onActivity(scenario) { line.importantForAccessibility })
			val info = onActivity(scenario) { line.createAccessibilityNodeInfo() }
			assertEquals(
				listOf(true, true, "Last backup failed"),
				listOf(info.isScreenReaderFocusable, info.isContentInvalid, info.error?.toString()),
			)
		}
	}

	@Test
	fun uiAutomatorFindsHiddenCardPreviewWhileDirectAccessibilityInfoHidesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Card preview")
			val device = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
			assertNotNull("UiAutomator finds hidden Card preview text", device.wait(Until.findObject(By.text("Card preview")), 5_000))
			assertNotNull("UiAutomator finds hidden Try it button text", device.wait(Until.findObject(By.text("Try it")), 5_000))
			val previewNodes = InstrumentationRegistry.getInstrumentation().uiAutomation.rootInActiveWindow
				?.findAccessibilityNodeInfosByText("Card preview").orEmpty()
			assertTrue(
				"UiAutomator marks hidden Card preview text as unimportant: $previewNodes",
				previewNodes.any { it.text?.toString() == "Card preview" && !it.isImportantForAccessibility },
			)
			onActivity(scenario) { activity ->
				val preview = textNode(activity, "Card preview")
				assertNull("Card preview text is hidden from screen readers", preview.accessibilityNodeInfo())
				assertNull("NO_HIDE_DESCENDANTS preview host hides its provider from screen readers", preview.host.accessibilityNodeProvider)
			}
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun theCardPreviewAndTheButtonInItAreNotSeenByServices() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Card preview")
			val preview = onActivity(scenario) { element(it, "Card preview") }
			val button = onActivity(scenario) { element(it, "Try it") }
			// The preview is hidden and tells nothing else, and its button is hidden too, and labelled.
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, onActivity(scenario) { preview.importantForAccessibility })
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, onActivity(scenario) { button.importantForAccessibility })
			assertFalse(onActivity(scenario) { button.isScreenReaderFocusable })
			servicesOn(scenario)

			val seen = asAScreenReader { accessibleTexts() }
			assertTrue("a service finds the texts around the preview in $seen", "Require name" in seen)
			assertFalse("a service finds the preview in $seen", "Card preview" in seen || "Try it" in seen)
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun theExpandedSectionIsAPaneThatTellsServicesWhenItAppearsAndGoes() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startCollapsed(scenario)
			servicesOn(scenario)

			val appeared = automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Advanced") } },
				{ paneChanged(it, AccessibilityEvent.CONTENT_CHANGE_TYPE_PANE_APPEARED) },
				5_000,
			)
			assertEquals("Advanced settings", appeared.source?.paneTitle?.toString())
			automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Advanced") } },
				{ paneChanged(it, AccessibilityEvent.CONTENT_CHANGE_TYPE_PANE_DISAPPEARED) },
				5_000,
			)
		}
	}

	@Test
	fun aScreenReaderIsOfferedTheDismissOfTheTipInTheExpandedSectionWhichHidesIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			startCollapsed(scenario)
			assertTrue(onActivity(scenario) { element(it, "Advanced").performAccessibilityAction(AccessibilityNodeInfo.ACTION_EXPAND, null) })
			shown(scenario, TIP)
			// The tip tells nothing of itself, so its dismiss alone makes it important, and it is no stop for a screen reader.
			val tip = onActivity(scenario) { element(it, TIP) }
			assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_YES, onActivity(scenario) { tip.importantForAccessibility })
			assertFalse(onActivity(scenario) { tip.isScreenReaderFocusable })
			servicesOn(scenario)

			val node = asAScreenReader { seenShowing(TIP) }
			assertTrue("the tip offers its dismiss: ${node.actionList}", AccessibilityAction.ACTION_DISMISS in node.actionList)
			assertTrue(node.performAction(AccessibilityNodeInfo.ACTION_DISMISS))
			texts(scenario) { texts -> texts.none { it.text == TIP } && texts.any { it.text == "Status: Tip dismissed" } }
		}
	}

	@Test
	fun theMessageIsOneStopThatTellsWhatItIsAndOffersItsOwnActionsWhichReachTheApp() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Settings")
			val message = onActivity(scenario) { tagged(it, "message") }
			val info = onActivity(scenario) { message.createAccessibilityNodeInfo() }
			assertEquals("Message", AccessibilityNodeInfoCompat.wrap(info).roleDescription?.toString())
			assertTrue(onActivity(scenario) { message.isScreenReaderFocusable })
			val offered = info.actionList.filter { it.label != null }
			assertEquals(listOf("Archive", "Delete"), offered.map { it.label.toString() })

			assertTrue(onActivity(scenario) { message.performAccessibilityAction(offered[1].id, null) })
			shown(scenario, "Status: Message Delete")
		}
	}

	@Test
	fun aScreenReaderReachesTheMessageBeforeTheSaveButton() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Settings")
			assertEquals("save", seenTagged("message").traversalBefore?.viewIdResourceName)
			assertEquals("message", seenTagged("save").traversalAfter?.viewIdResourceName)
		}
	}

	@Test
	fun thePlansTellTheirGridAndEachPlanItsPlaceInIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Settings")
			val plans = onActivity(scenario) { tagged(it, "plans").createAccessibilityNodeInfo() }
			assertEquals(1, plans.collectionInfo.rowCount)
			assertEquals(2, plans.collectionInfo.columnCount)
			val pro = onActivity(scenario) { element(it, "Pro").createAccessibilityNodeInfo() }
			assertEquals(0, pro.collectionItemInfo.rowIndex)
			assertEquals(1, pro.collectionItemInfo.columnIndex)
		}
	}

	@EmulatorOnly(Needs.ACCESSIBILITY_SERVICES)
	@Test
	fun savingTellsServicesTheSettingsWereSaved() {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			shown(scenario, "Settings")
			servicesOn(scenario)

			val announced = automation.executeAndWaitForEvent(
				{ scenario.onActivity { click(it, "Save") } },
				{ it.eventType == AccessibilityEvent.TYPE_ANNOUNCEMENT },
				5_000,
			)
			assertEquals(listOf("Settings saved"), announced.text.map { it.toString() })
		}
	}

	private fun shown(scenario: ActivityScenario<GpuiActivity>, text: String) {
		texts(scenario) { texts -> texts.any { it.text == text } }
	}

	private fun tagged(activity: GpuiActivity, tag: String): View =
		checkNotNull(activity.findViewById<View>(android.R.id.content).findViewWithTag(tag)) { "nothing is tagged $tag" }

	private fun seenTagged(tag: String): AccessibilityNodeInfo {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			automation.rootInActiveWindow?.let { root -> taggedIn(root, tag)?.let { return it } }
			check(SystemClock.uptimeMillis() < deadline) { "a service never sees $tag" }
			SystemClock.sleep(50)
		}
	}

	private fun taggedIn(node: AccessibilityNodeInfo, tag: String): AccessibilityNodeInfo? =
		node.takeIf { it.viewIdResourceName == tag }
			?: (0 until node.childCount).firstNotNullOfOrNull { index -> node.getChild(index)?.let { taggedIn(it, tag) } }

	// The app's state outlasts an activity, so each test starts by putting what it reads in a known
	// state, as a service would.

	private fun startUnchecked(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		if (!isChecked(onActivity(scenario) { element(it, "Remember me").createAccessibilityNodeInfo() })) {
			scenario.onActivity { click(it, "Remember me") }
			shown(scenario, "Status: Remember me on")
		}
		scenario.onActivity { click(it, "Remember me") }
		shown(scenario, "Status: Remember me off")
	}

	private fun startSizeSlider(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		setCheckbox(scenario, "Size slider", true, "Size slider")
	}

	private fun startNotificationsOn(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		if (isChecked(onActivity(scenario) { element(it, "Notifications").createAccessibilityNodeInfo() })) return
		scenario.onActivity { click(it, "Notifications") }
		shown(scenario, "Status: Notifications on")
	}

	private fun startAtHalf(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		assertTrue(onActivity(scenario) { setValue(volume(it), 50f) })
		shown(scenario, "Volume: 50")
	}

	private fun startCollapsed(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		val advanced = onActivity(scenario) { element(it, "Advanced").createAccessibilityNodeInfo() }
		if (AccessibilityAction.ACTION_COLLAPSE !in advanced.actionList) return
		assertTrue(onActivity(scenario) { element(it, "Advanced").performAccessibilityAction(AccessibilityNodeInfo.ACTION_COLLAPSE, null) })
		texts(scenario) { texts -> texts.none { it.text == "Developer options" } }
	}

	private fun startGeneral(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		scenario.onActivity { click(it, "General") }
		shown(scenario, "Status: Tab General")
	}

	private fun startMetric(scenario: ActivityScenario<GpuiActivity>) {
		shown(scenario, "Settings")
		scenario.onActivity { click(it, "Metric") }
		shown(scenario, "Status: Units Metric")
	}

	private fun startName(
		scenario: ActivityScenario<GpuiActivity>,
		required: Boolean,
		name: String,
		hidden: Boolean = false,
		labelled: Boolean = true,
	) {
		shown(scenario, "Require name")
		setCheckbox(scenario, "Edit name", false, "Editing name")
		awaitKeyboardGone(scenario)
		setCheckbox(scenario, "Require name", required, "Name required")
		setCheckbox(scenario, "Hide name", hidden, "Name hidden")
		setCheckbox(scenario, "Label name", labelled, "Name label")
		scenario.onActivity { nameInput(it).setText(name) }
		val label = when {
			!labelled -> null
			required -> "Name (required)"
			else -> "Name"
		}
		val invalid = required && name.isEmpty() || name.length > 20
		await("the name input as the app has it") {
			val input = onActivity(scenario) { nameInput(it).createAccessibilityNodeInfo() }
			val named = when {
				hidden -> input.isPassword && input.contentDescription?.toString() == label
				name.isEmpty() -> input.text.isNullOrEmpty() && input.hintText?.toString() == listOfNotNull(label, "First and last").joinToString(", ")
				else -> input.text?.toString() == name && input.tooltipText?.toString() == label
			}
			named && input.isContentInvalid == invalid
		}
	}

	private fun setCheckbox(scenario: ActivityScenario<GpuiActivity>, label: String, on: Boolean, status: String) {
		if (isChecked(onActivity(scenario) { element(it, label).createAccessibilityNodeInfo() }) == on) return
		scenario.onActivity { click(it, label) }
		shown(scenario, "Status: $status ${if (on) "on" else "off"}")
	}

	private fun nameInput(activity: GpuiActivity): EditText =
		checkNotNull(firstInput(activity.findViewById(android.R.id.content))) { "the app shows no text input" }

	private fun firstInput(view: View): EditText? {
		if (view is EditText) return view
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { firstInput(view.getChildAt(it)) }
	}

	private fun firstLetter(scenario: ActivityScenario<GpuiActivity>): Text {
		scenario.onActivity { activity ->
			val input = nameInput(activity)
			input.requestRectangleOnScreen(Rect(0, 0, input.width, input.height), true)
		}
		return onActivity(scenario) { activity ->
			val input = nameInput(activity)
			val shown = Rect()
			check(input.getGlobalVisibleRect(shown)) { "the input is not on screen" }
			val x = shown.left + input.totalPaddingLeft + 1
			Text(input.text.toString(), Rect(x, shown.centerY(), x, shown.centerY()))
		}
	}

	private data class Told(val text: List<String>, val description: String?)

	private fun told(scenario: ActivityScenario<GpuiActivity>, type: Int, act: () -> Unit): Told {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		servicesOn(scenario)
		automation.waitForIdle(500, 10_000)
		val app = InstrumentationRegistry.getInstrumentation().targetContext.packageName
		val event = automation.executeAndWaitForEvent(act, { it.eventType == type && it.packageName == app }, 10_000)
		return Told(event.text.map { it.toString() }, event.contentDescription?.toString())
	}

	private fun toldAround(scenario: ActivityScenario<GpuiActivity>): Told =
		onActivity(scenario) { activity ->
			@Suppress("DEPRECATION") // Its replacement, a constructor, came in API 30.
			val event = AccessibilityEvent.obtain(AccessibilityEvent.TYPE_VIEW_FOCUSED)
			event.text.add("Around")
			(nameInput(activity).parent as View).dispatchPopulateAccessibilityEvent(event)
			Told(event.text.map { it.toString() }, event.contentDescription?.toString())
		}

	private fun toldAsTheAppFocuses(scenario: ActivityScenario<GpuiActivity>): Told =
		told(scenario, AccessibilityEvent.TYPE_VIEW_FOCUSED) { scenario.onActivity { click(it, "Edit name") } }

	private fun tooltipped(node: AccessibilityNodeInfo, tooltip: String): Boolean =
		node.tooltipText?.toString() == tooltip ||
			(0 until node.childCount).any { index -> node.getChild(index)?.let { tooltipped(it, tooltip) } == true }

	private fun select(input: View, start: Int, end: Int): Boolean {
		val arguments = Bundle()
		arguments.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, start)
		arguments.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, end)
		return input.performAccessibilityAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, arguments)
	}

	private fun seenShowing(label: String): AccessibilityNodeInfo {
		val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			automation.rootInActiveWindow?.let { root -> showingIn(root, label)?.let { return it } }
			check(SystemClock.uptimeMillis() < deadline) { "a service never sees $label" }
			SystemClock.sleep(50)
		}
	}

	private fun showingIn(node: AccessibilityNodeInfo, label: String): AccessibilityNodeInfo? =
		node.takeIf { shows(it, label) }
			?: (0 until node.childCount).firstNotNullOfOrNull { index -> node.getChild(index)?.let { showingIn(it, label) } }

	private fun paneChanged(event: AccessibilityEvent, change: Int): Boolean =
		event.eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED &&
			event.contentChangeTypes and change != 0 &&
			event.text.map { it.toString() } == listOf("Advanced settings")

	private fun holds(node: AccessibilityNodeInfo, label: String): Boolean =
		shows(node, label) || (0 until node.childCount).any { index -> node.getChild(index)?.let { holds(it, label) } == true }

	private fun shows(node: AccessibilityNodeInfo, label: String): Boolean =
		node.childCount == 1 && node.getChild(0)?.text?.toString() == label

	private fun volume(activity: GpuiActivity): View =
		checkNotNull(labelled(activity.findViewById(android.R.id.content), "Volume")) { "nothing is labelled Volume" }

	private fun labelled(view: View, label: String): View? {
		if (view.contentDescription?.toString() == label) return view
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { labelled(view.getChildAt(it), label) }
	}

	private fun stateDescription(view: View): String? =
		stateDescription(view.createAccessibilityNodeInfo())

	private fun textSize(activity: GpuiActivity): NestedScrollView =
		checkNotNull(labelled(activity.findViewById(android.R.id.content), "Text size")) { "nothing is labelled Text size" } as NestedScrollView

	private fun sample(activity: GpuiActivity): NestedScrollView =
		checkNotNull(firstScroll(activity.findViewById(android.R.id.content))) { "the app shows no view that scrolls" }

	private fun firstScroll(view: View): NestedScrollView? {
		if (view is NestedScrollView) return view
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { firstScroll(view.getChildAt(it)) }
	}

	private fun scrollFromItsTop(box: NestedScrollView, action: Int) {
		box.scrollTo(0, 0)
		val took = box.performAccessibilityAction(action, null)
		assertTrue("the box, ${box.height} px high at ${box.scrollY} of ${box.getChildAt(0).height - box.height} px, takes a scroll", took)
	}

	private fun setValue(slider: View, value: Float): Boolean {
		val arguments = Bundle()
		arguments.putFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, value)
		return slider.performAccessibilityAction(AccessibilityAction.ACTION_SET_PROGRESS.id, arguments)
	}

	private fun moves(info: AccessibilityNodeInfo): Set<AccessibilityAction> =
		info.actionList.intersect(
			setOf(
				AccessibilityAction.ACTION_SET_PROGRESS,
				AccessibilityAction.ACTION_SCROLL_FORWARD,
				AccessibilityAction.ACTION_SCROLL_BACKWARD,
				AccessibilityAction.ACTION_SCROLL_UP,
				AccessibilityAction.ACTION_SCROLL_DOWN,
			),
		)

	private fun units(activity: GpuiActivity): List<Boolean> =
		listOf("Metric", "Imperial").map { unit ->
			val info = element(activity, unit).createAccessibilityNodeInfo()
			assertTrue("$unit is checkable", info.isCheckable)
			assertFalse("$unit is told as checked and not as selected", info.isSelected)
			val chosen = isChecked(info)
			assertEquals("$unit's state", if (chosen) "Selected" else "Not selected", stateDescription(info))
			chosen
		}

	private fun assertTabs(scenario: ActivityScenario<GpuiActivity>, chosen: String, other: String) {
		for ((tab, selected) in listOf(chosen to true, other to false)) {
			val info = onActivity(scenario) { element(it, tab).createAccessibilityNodeInfo() }
			assertEquals(
				"$tab is selected, clickable and offers a click",
				listOf(selected, !selected, !selected),
				listOf(info.isSelected, info.isClickable, AccessibilityAction.ACTION_CLICK in info.actionList),
			)
			assertFalse("$tab is told as selected and not as checked", info.isCheckable)
			assertEquals("$tab's role and state", "Tab" to null, AccessibilityNodeInfoCompat.wrap(info).roleDescription?.toString() to stateDescription(info))
		}
	}

	private fun assertRange(value: Float, info: AccessibilityNodeInfo) {
		val range = checkNotNull(info.rangeInfo) { "the slider tells no range" }
		assertEquals(RangeInfo.RANGE_TYPE_FLOAT, range.type)
		assertEquals(0f, range.min)
		assertEquals(100f, range.max)
		assertEquals(value, range.current)
	}

	private fun clickLabel(view: View): String? =
		view.createAccessibilityNodeInfo().actionList.single { it.id == AccessibilityNodeInfo.ACTION_CLICK }.label?.toString()

	private fun isChecked(info: AccessibilityNodeInfo): Boolean =
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
			info.checked == AccessibilityNodeInfo.CHECKED_STATE_TRUE
		} else {
			@Suppress("DEPRECATION")
			info.isChecked
		}

	private companion object {
		const val TIP = "Tip: a service steps the volume by 5"
	}
}
