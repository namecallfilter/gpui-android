package io.github.namecallfilter.gpui.examples

import android.accessibilityservice.AccessibilityService
import android.app.Activity
import android.app.Instrumentation
import android.content.ClipData
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import androidx.core.content.IntentCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class IntentsTest {
	private val instrumentation = InstrumentationRegistry.getInstrumentation()

	// Single test that mutates runtime permission; revoking it kills the instrumentation process.
	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun theUserIsAskedForAPermissionAcrossActivitiesUntilTheyGrantIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "Contacts: denied")

			tap(scenario, "Ask for contacts")
			awaitButton("Allow")
			makeAgain(scenario)
			awaitButton("Don’t allow", "Don't allow", "Deny").click()
			awaitText(scenario, "Contacts: denied, and to be explained")

			tap(scenario, "Ask for contacts")
			awaitButton("Allow").click()
			awaitText(scenario, "Contacts: granted")

			val started = whileAnswering(null) {
				tap(scenario, "Ask for contacts")
				tap(scenario, "Share")
				awaitText(scenario, "Share sheet opened")
			}
			assertEquals("a permission that the app has is not asked for", listOf(Intent.ACTION_CHOOSER), started.map { it.action })
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun theResultOfAPickerReachesTheAppOnceItsActivityWasMadeAgain() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Pick a file")
			awaitPicker()
			makeAgain(scenario)
			assertEquals("the request waits in the Activity made again", 1, onActivity(scenario) { fragments(it) })
			instrumentation.uiAutomation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
			awaitText(scenario, "File: none picked")
			assertEquals("nothing waits in the Activity any more", 0, onActivity(scenario) { fragments(it) })
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aRequestFailsOnceItsActivityFinishes() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Pick a file")
			awaitPicker()
			onActivity(scenario) { it.finish() }
		}
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "File: no Activity shows the app, or the one in use was destroyed")
		}
	}

	@Test
	fun thePickersAreAskedForWhatTheAppWantsAndWhatTheyGiveIsShared() {
		val photos = List(4) { Uri.parse("content://photos/$it") }
		val picked = Intent().apply {
			clipData = ClipData.newRawUri(null, photos[0]).apply { photos.drop(1).forEach { addItem(ClipData.Item(it)) } }
		}
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val (photoPicker) = whileAnswering(picked) {
				tap(scenario, "Pick photos")
				awaitText(scenario, "Photos: 3 picked")
			}
			assertEquals("image/*", photoPicker.type)

			val (sheet) = whileAnswering(null) {
				tap(scenario, "Share")
				awaitText(scenario, "Share sheet opened")
			}
			val shared = IntentCompat.getParcelableExtra(sheet, Intent.EXTRA_INTENT, Intent::class.java)!!
			assertEquals(Intent.ACTION_SEND_MULTIPLE, shared.action)
			assertEquals("image/*", shared.type)
			assertEquals(photos.take(3), IntentCompat.getParcelableArrayListExtra(shared, Intent.EXTRA_STREAM, Uri::class.java))
			assertTrue(shared.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION != 0)

			val file = Uri.parse("content://files/1")
			val (filePicker) = whileAnswering(Intent().setData(file)) {
				tap(scenario, "Pick a file")
				awaitText(scenario, "File: $file")
			}
			assertEquals(Intent.ACTION_OPEN_DOCUMENT, filePicker.action)
			assertArrayEquals(arrayOf("text/*", "application/pdf"), filePicker.getStringArrayExtra(Intent.EXTRA_MIME_TYPES))
			assertEquals(setOf(Intent.CATEGORY_OPENABLE), filePicker.categories)
			assertEquals(false, filePicker.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, true))
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aPickedFileIsReadAndCanBeReadOnceItsActivityFinishesIfTheAppKeptIt() {
		val resolver = instrumentation.targetContext.contentResolver
		resolver.persistedUriPermissions.forEach { resolver.releasePersistableUriPermission(it.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
		val name = "gpui-${System.nanoTime()}.txt"
		val download = checkNotNull(
			resolver.insert(
				MediaStore.Downloads.EXTERNAL_CONTENT_URI,
				ContentValues().apply {
					put(MediaStore.MediaColumns.DISPLAY_NAME, name)
					put(MediaStore.MediaColumns.MIME_TYPE, "text/plain")
				},
			),
		)
		try {
			checkNotNull(resolver.openOutputStream(download)).use { it.write("first line\nsecond line\n".toByteArray()) }
			val read = "Read: $name, text/plain, 23 bytes: first line"
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				val before = texts(scenario) { true }.first { it.text.startsWith("File: ") }.text
				pick(scenario, name)
				texts(scenario) { texts -> texts.any { it.text.startsWith("File: content://") && it.text != before } }
				tap(scenario, "Read it")
				awaitText(scenario, read)
			}
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				// Android 10 lets an app go on reading a file that it was only offered to keep.
				if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
					tap(scenario, "Read it")
					texts(scenario) { texts -> texts.any { it.text.startsWith("Read: ") && "SecurityException" in it.text } }
				}

				pick(scenario, name)
				tap(scenario, "Keep it")
				awaitText(scenario, "Kept files: 1")
			}
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				tap(scenario, "Read it")
				awaitText(scenario, read)
				tap(scenario, "Let go of it")
				awaitText(scenario, "Kept files: 0")
			}
		} finally {
			resolver.delete(download, null, null)
		}
	}

	private fun pick(scenario: ActivityScenario<GpuiActivity>, name: String) {
		tap(scenario, "Pick a file")
		var file: AccessibilityNodeInfo? = null
		await("the picker to show $name") {
			file = instrumentation.uiAutomation.rootInActiveWindow?.findAccessibilityNodeInfosByText(name)?.firstOrNull()
			file != null
		}
		// Android 10's picker gives a file's row the click action without marking the row clickable.
		generateSequence(file) { it.parent }.first { AccessibilityAction.ACTION_CLICK in it.actionList }.click()
		awaitText(scenario, "Pick a file")
	}

	@Test
	fun aLinkThatStartsTheActivityAndOneThatComesToItReachTheAppOnceEach() {
		val context = instrumentation.targetContext
		fun link(name: String) = Intent(Intent.ACTION_VIEW, Uri.parse("gpui-intents://$name")).setPackage(context.packageName)

		ActivityScenario.launch<GpuiActivity>(link("starts")).use { scenario ->
			val first = awaitLink(scenario, "starts")
			val started = onActivity(scenario) { it }

			context.startActivity(link("comes").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
			assertEquals(first + 1, awaitLink(scenario, "comes"))
			assertSame(started, onActivity(scenario) { it })

			scenario.recreate()
			assertNotSame(started, onActivity(scenario) { it })
			context.startActivity(link("again").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
			assertEquals("the Activity made again is given no link again", first + 2, awaitLink(scenario, "again"))
		}
	}

	@Test
	fun aSharedIntentReachesTheAppWithItsFilesAndTheExtrasThatJsonHolds() {
		val context = instrumentation.targetContext
		// No provider has this authority, so Android grants nothing for it and throws nothing.
		val file = Uri.parse("content://gpui-intents.none/1")
		val shared = Intent(Intent.ACTION_SEND).setClass(context, GpuiActivity::class.java)
			.setType("text/plain")
			.putExtra(Intent.EXTRA_TEXT, "Hi")
			.putExtra(Intent.EXTRA_STREAM, file)
			.putExtra("counts", intArrayOf(1, 2))
			.putExtra("ratio", Double.NaN)
			.putExtra("nested", Bundle())

		ActivityScenario.launch<GpuiActivity>(shared).use { scenario ->
			awaitText(scenario, "Link 1: text/plain, $file, android.intent.extra.TEXT=\"Hi\", counts=[1,2]")
		}
	}

	private fun awaitLink(scenario: ActivityScenario<GpuiActivity>, name: String): Int {
		val shown = Regex("Link (\\d+): gpui-intents://$name")
		return texts(scenario) { texts -> texts.any { shown.matches(it.text) } }
			.firstNotNullOf { shown.matchEntire(it.text) }.groupValues[1].toInt()
	}

	private fun whileAnswering(data: Intent?, block: () -> Unit): List<Intent> {
		val started = ArrayList<Intent>()
		val monitor = object : Instrumentation.ActivityMonitor() {
			override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult {
				started += intent
				return Instrumentation.ActivityResult(Activity.RESULT_OK, data)
			}
		}
		instrumentation.addMonitor(monitor)
		try {
			block()
		} finally {
			instrumentation.removeMonitor(monitor)
		}
		return started
	}

	private fun makeAgain(scenario: ActivityScenario<GpuiActivity>) {
		val shown = onActivity(scenario) { it }
		instrumentation.runOnMainSync { shown.recreate() }
		await("the Activity to be made again") { shown.isDestroyed }
	}

	// Excludes androidx.lifecycle's ReportFragment added by ComponentActivity / lifecycle-process.
	@Suppress("DEPRECATION")
	private fun fragments(activity: Activity): Int = activity.fragmentManager.fragments.count { it.javaClass.simpleName == "ResultFragment" }

	private fun awaitPicker() = await("the picker") {
		instrumentation.uiAutomation.rootInActiveWindow?.packageName.let { it != null && it != instrumentation.targetContext.packageName }
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun tap(scenario: ActivityScenario<GpuiActivity>, button: String) = tap(awaitText(scenario, button))

	private fun awaitButton(vararg labels: String): AccessibilityNodeInfo {
		var found: AccessibilityNodeInfo? = null
		await("a button ${labels.first()}") {
			val window = instrumentation.uiAutomation.rootInActiveWindow
			found = labels.firstNotNullOfOrNull { label ->
				window?.findAccessibilityNodeInfosByText(label)?.firstOrNull { it.isClickable && it.text?.toString().equals(label, ignoreCase = true) }
			}
			found != null
		}
		return found!!
	}

	private fun AccessibilityNodeInfo.click() = check(performAction(AccessibilityNodeInfo.ACTION_CLICK)) { "$text cannot be clicked" }
}
