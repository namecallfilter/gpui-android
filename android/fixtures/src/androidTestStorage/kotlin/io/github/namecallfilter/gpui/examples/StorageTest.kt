package io.github.namecallfilter.gpui.examples

import android.content.Context
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import java.io.File
import java.security.KeyStore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class StorageTest {
	private val context = InstrumentationRegistry.getInstrumentation().targetContext

	@Test
	fun theDirectoriesAreThoseOfTheAppsContext() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			awaitText(scenario, "Files: ${context.filesDir.path}")
			awaitText(scenario, "Cache: ${context.cacheDir.path}")
			awaitText(scenario, "No backup: ${context.noBackupFilesDir.path}")
			awaitText(scenario, "External files: ${context.getExternalFilesDir(null)!!.path}")
			awaitText(scenario, "External cache: ${context.externalCacheDir!!.path}")
		}
	}

	@Test
	fun aNoteIsAPreferenceThatTheAppsAndroidCodeReadsAndWrites() {
		val preferences = context.getSharedPreferences("io.github.namecallfilter.gpui.preferences", Context.MODE_PRIVATE)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Save a note")
			val saved = texts(scenario) { texts -> texts.any { it.text.matches(NOTE) } }.first { it.text.matches(NOTE) }.text
			assertEquals(saved, "Note: ${preferences.getString("note", null)}")

			assertTrue(preferences.edit().putString("note", "From Kotlin").commit())
			tap(scenario, "Read the note")
			awaitText(scenario, "Note: From Kotlin")
		}
	}

	@Test
	fun aSecretIsEncryptedUnderAKeystoreKeyAndKeptOutOfBackups() {
		val secrets = File(context.noBackupFilesDir, "io.github.namecallfilter.gpui.secrets")
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			tap(scenario, "Save a secret")
			val saved = texts(scenario) { texts -> texts.any { it.text.matches(SECRET) } }.first { it.text.matches(SECRET) }.text
			val token = saved.removePrefix("Secret: ")
			val files = secrets.listFiles()!!.toList()
			assertEquals("one file holds the one secret", 1, files.size)
			assertFalse("the file holds no plain text", String(files[0].readBytes(), Charsets.ISO_8859_1).contains(token))
			val keys = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
			assertTrue(keys.containsAlias("io.github.namecallfilter.gpui.secrets"))

			tap(scenario, "Forget the secret")
			awaitText(scenario, "Secret: none")
			assertEquals(emptyList<File>(), secrets.listFiles()!!.toList())
		}
	}

	private fun awaitText(scenario: ActivityScenario<GpuiActivity>, text: String): Text =
		texts(scenario) { texts -> texts.any { it.text == text } }.first { it.text == text }

	// The directories push the buttons down once the app has read them.
	private fun tap(scenario: ActivityScenario<GpuiActivity>, button: String) {
		texts(scenario) { texts -> texts.any { it.text.startsWith("External cache: ") } }
		tap(awaitText(scenario, button))
	}

	private companion object {
		val NOTE = Regex("Note: Note \\d+")
		val SECRET = Regex("Secret: Token \\d+")
	}
}
