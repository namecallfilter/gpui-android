package io.github.namecallfilter.gpui.examples

import android.os.Build
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class LoginTest {
	@Test
	fun eachInputHasTheAutofillHintsOfWhatItHolds() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Sign in" } }
			scenario.onActivity {
				val username = input(it, "Email address")
				val password = input(it, "Password")
				assertArrayEquals(arrayOf(View.AUTOFILL_HINT_USERNAME, View.AUTOFILL_HINT_EMAIL_ADDRESS), username.autofillHints)
				// On Android 15 and later a TextView of a password adds a hint of its own to those it is given.
				assertEquals(listOf(View.AUTOFILL_HINT_PASSWORD), password.autofillHints?.filter { it != "passwordAuto" })
				assertTrue(username.isImportantForAutofill && password.isImportantForAutofill)
			}
		}
	}

	@EmulatorOnly(Needs.OTHER_APPS)
	@Test
	fun aSignInWithAPasskeyEndsAsTheCredentialManagerSays() {
		// Before Android 14 the Credential Manager is Google Play services', whose version on an emulator image may be too old.
		assumeTrue("Android has a Credential Manager of its own", Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(awaitText(scenario, "Sign in with a passkey"))
			// The Credential Manager says that the user has no passkey for the website, or shows its sheet, as Google Play
			// services does to offer one from another device, which the test closes.
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (onActivity(scenario) { it.hasWindowFocus() }) {
				if (onActivity(scenario) { textViewOrNull(it, "Passkey: none for example.com") != null }) return
				check(SystemClock.uptimeMillis() < deadline) { "the Credential Manager neither answered nor showed its sheet" }
				SystemClock.sleep(16)
			}
			shell("input keyevent KEYCODE_BACK")
			awaitText(scenario, "Passkey: cancelled")
		}
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	private fun input(activity: GpuiActivity, hint: String): EditText =
		checkNotNull(find(activity.findViewById(android.R.id.content), hint)) { "the app shows no input with the hint $hint" }

	private fun find(view: View, hint: String): EditText? = when (view) {
		is EditText -> view.takeIf { it.hint?.toString() == hint }
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), hint) }
		else -> null
	}
}
