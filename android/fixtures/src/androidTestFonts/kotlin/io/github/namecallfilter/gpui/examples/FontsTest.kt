package io.github.namecallfilter.gpui.examples

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.os.Process
import android.text.TextPaint
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class FontsTest {
	@Test
	fun theEmThatTheTestsMeasureByIsAhemsSquareGlyphAtTheTextSize() {
		assertEquals("the em is the text size, to a pixel", TEXT_SIZE, EM, 1f)
		val glyph = Rect().also { AHEM.getTextBounds("X", 0, 1, it) }
		assertEquals("Ahem's glyph is square, to a pixel", glyph.width().toFloat(), glyph.height().toFloat(), 1f)
	}

	@Test
	fun aFamilyThatTheAppBringsIsDrawnInItsFontsOfNormalWidthAlone() {
		assertEquals("Regular, in Ahem and not in its condensed face", 7 * EM, widths().getValue("Regular"), SLACK)
	}

	@Test
	fun aWeightIsDrawnInTheFamilysFontNearestToIt() {
		val widths = widths()
		assertEquals("500 is drawn in the regular face", 6 * EM, widths.getValue("Medium"), SLACK)
		assertEquals("600 is drawn in the bold face", 8 * 2 * EM, widths.getValue("Semibold"), SLACK)
		assertEquals(4 * 2 * EM, widths.getValue("Bold"), SLACK)
	}

	@Test
	fun anItalicThatTheFamilyHasNoFontOfIsDrawnInItsUprightFontSlanted() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val texts = texts(scenario) { texts -> texts.any { it.text == "Unknown" } }
			assertEquals(6 * EM, width(texts, "Italic"), SLACK)
			val slant = onActivity(scenario) { activity -> listOf("Regular", "Italic").associateWith { slant(activity, it) } }
			assertTrue("Regular is drawn upright: $slant", abs(slant.getValue("Regular")) <= 1)
			assertTrue("Italic is slanted: $slant", slant.getValue("Italic") > EM / 8)
		}
	}

	@Test
	fun aVariableFontIsDrawnAtTheAskedWeightAlongItsWeightAxisAndPastItsEndAtItsEnd() {
		val widths = widths()
		for ((text, scale) in listOf("V4" to 2.2f, "V6" to 3f, "V9" to 3f)) {
			assertEquals("each glyph of $text", scale * EM, widths.getValue(text) / text.length, 1f)
		}
	}

	@Test
	fun aWeightPastAVariableFontsAxisIsMadeBoldAsAWeightPastAFamilysHeaviestFontIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Unknown" } }
			val ink = onActivity(scenario) { activity ->
				listOf("V6", "V9", "Bold", "Black").associateWith { ink(activity, it) }
			}
			assertEquals("600, within the axis, is not made bold: $ink", ink.getValue("Bold"), ink.getValue("V6"), 0.5f)
			assertEquals(
				"900 is made bolder than the axis's end, 600, as Ahem at 900 is than its bold face, at 700: $ink",
				ink.getValue("Black") > ink.getValue("Bold") + 0.5f,
				ink.getValue("V9") > ink.getValue("V6") + 0.5f,
			)
		}
	}

	@Test
	fun eachRunIsDrawnInTheFamilysFontOfItsWeight() {
		assertEquals("3 regular and 4 bold glyphs", (3 + 4 * 2) * EM, widths().getValue("RunBold"), SLACK)
	}

	@Test
	fun anInputAndItsHintAreDrawnInTheFamily() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Unknown" } }
			val (hint, width) = onActivity(scenario) {
				val input = input(it, "Hint")
				input.hint.toString() to input.paint.measureText(input.hint.toString())
			}
			assertEquals(hint.length * EM, width, SLACK)
		}
	}

	@Test
	fun aFamilyThatNeitherTheAppNorTheDeviceHasIsDrawnInTheDevicesDefault() {
		assertEquals(default("Unknown"), widths().getValue("Unknown"), SLACK)
	}

	@EmulatorOnly(Needs.ANDROID_FILES)
	@Test
	fun theHostWarnsOnceOfTheFontsThatTheApkHoldsCompressed() {
		// Each activity makes a view of its own, so a second view that read the fonts again would warn again.
		repeat(2) {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				texts(scenario) { texts -> texts.any { it.text == "Unknown" } }
			}
		}
		val warnings = shell("logcat -d --pid=${Process.myPid()} -s gpui:W").lines().filter { "noCompress" in it }
		assertEquals("one warning of compressed fonts: $warnings", 1, warnings.size)
		assertTrue(
			"the warning names the example's fonts, which the APK holds compressed: ${warnings[0]}",
			"assets/fonts/Ahem.ttf" in warnings[0] && "assets/fonts/Ahem-Bold.ttf" in warnings[0],
		)
	}

	@EmulatorOnly(Needs.ANDROID_FILES)
	@Test
	fun aFontWhoseNamesReadButThatAndroidCannotBuildOrMakeAFamilyOfIsLeftOutWithAWarning() {
		assertEquals("Regular, in the family's other regular font", 7 * EM, widths().getValue("Regular"), SLACK)
		val warnings = shell("logcat -d --pid=${Process.myPid()} -s gpui:W").lines()
		assertTrue(
			"a warning names the font that Android cannot build: $warnings",
			warnings.any { "assets/fonts/Ahem-Broken.ttf could not be read as a font" in it },
		)
		assertTrue(
			"a warning names the font that Android cannot make a family of: $warnings",
			warnings.any { "assets/fonts/Ahem-NoCmap.ttf could not be read as a font" in it },
		)
	}

	@Test
	fun fontsAddedInTheTurnThatShowsTextInThemDrawItFromItsFirstFrame() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Never" } }
			val first = onActivity(scenario) { activity ->
				FloatArray(1) { Float.NaN }.also { first ->
					activity.window.decorView.viewTreeObserver.addOnPreDrawListener {
						val early = textNodeOrNull(activity, "Early")
						if (early != null && first[0].isNaN()) first[0] = early.width.toFloat()
						true
					}
				}
			}
			onActivity(scenario) { click(it, "Add early") }
			await("a frame that draws the line in Ahem Early") { !onActivity(scenario) { first[0] }.isNaN() }
			assertEquals(5 * 3 * EM, first[0], SLACK)
		}
	}

	@Test
	fun textInAFamilyThatGainsFontsIsDrawnInThemOnceTheyAreAdded() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = texts(scenario) { texts -> texts.any { it.text == "Row" } }
			assertEquals("Late before its font is added", default("Late"), width(before, "Late"), SLACK)
			onActivity(scenario) { click(it, "Add fonts") }
			val after = texts(scenario) { texts ->
				texts.any { it.text == "Added: fonts" } && abs(width(texts, "Late") - 4 * 3 * EM) <= SLACK
			}
			assertEquals("3 regular glyphs and 4 of Ahem Late", (3 + 4 * 3) * EM, width(after, "RunLate"), SLACK)
			assertEquals("a list's row", 3 * 3 * EM, width(after, "Row"), SLACK)
			val (hint, heights) = onActivity(scenario) {
				input(it, "Later").paint.measureText("Later") to (input(it, "Hint").height to input(it, "Later").height)
			}
			assertEquals("an input's hint", 5 * 3 * EM, hint, SLACK)
			assertEquals("an input measured again as tall as one in Ahem", heights.first, heights.second)
			assertEquals("the regular face that the app brings, before the one it adds", 7 * EM, width(after, "Regular"), SLACK)
		}
	}

	@Test
	fun textInAFamilyThatGainsAFontOfAStyleItHadNoneOfIsLaidOutAgainInItThoughTheAppShowsNothingNew() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = texts(scenario) { texts -> texts.any { it.text == "Quiet" } }
			assertEquals("Quiet in the regular face that the app brings, made bold", 5 * EM, width(before, "Quiet"), SLACK)
			onActivity(scenario) { click(it, "Add quietly") }
			texts(scenario) { texts -> abs(width(texts, "Quiet") - 5 * 3 * EM) <= SLACK }
		}
	}

	@Test
	fun fontsOfWhichOneIsUnreadableAreNoneOfThemAdded() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Never" } }
			onActivity(scenario) { click(it, "Add unreadable") }
			val texts = texts(scenario) { texts -> texts.any { it.text.startsWith("Added: none, font 1: ") } }
			assertEquals("Ahem Never, whose font was readable", default("Never"), width(texts, "Never"), SLACK)
		}
	}

	@Test
	fun aFontThatAndroidBuildsButCannotMakeAFamilyOfIsNotAdded() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Never" } }
			onActivity(scenario) { click(it, "Add without cmap") }
			val texts = texts(scenario) { texts -> texts.any { it.text.startsWith("Added: none, font 0: ") } }
			assertEquals("Ahem Never, still in the device's default", default("Never"), width(texts, "Never"), SLACK)
		}
	}

	@Test
	fun aVariableFontIsDrawnAtTheValuesOfItsAxesThatTheTextGives() {
		val widths = widths()
		assertEquals("each glyph of W1, at the axis's default", EM, widths.getValue("W1") / 2, 1f)
		assertEquals("each glyph of W2, halfway along the axis", 2 * EM, widths.getValue("W2") / 2, 1f)
	}

	@Test
	fun aTypefaceRegisteredForAFamilyDrawsTheTextShownInIt() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = texts(scenario) { texts -> texts.any { it.text == "Reg" } }
			assertEquals("Reg before its family is registered", default("Reg"), width(before, "Reg"), SLACK)
			GpuiHost.registerFontFamily("Ahem Registered", Typeface.Builder(app.assets, "fonts/Ahem-Bold.ttf").build())
			texts(scenario) { texts -> abs(width(texts, "Reg") - 3 * 2 * EM) <= SLACK }
		}
	}

	@Test
	fun theFontsOfARegisteredFileDrawTheTextShownInTheirFamily() {
		val file = File(app.cacheDir, "AhemFile.ttf")
		app.assets.open("AhemFile.ttf").use { font -> file.outputStream().use { font.copyTo(it) } }
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario) { texts -> texts.any { it.text == "Fil" } }
			GpuiHost.registerFontFile(file)
			texts(scenario) { texts -> abs(width(texts, "Fil") - 3 * 3 * EM) <= SLACK }
		}
	}

	@Test
	fun aFileThatIsNotAFontIsRefused() {
		val file = File(app.cacheDir, "words.ttf").apply { writeText("These are words, and not a font that the host reads.") }
		assertThrows(IllegalArgumentException::class.java) { GpuiHost.registerFontFile(file) }
	}

	private fun widths(): Map<String, Float> = ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
		texts(scenario) { texts -> texts.any { it.text == "Unknown" } }.associate { it.text to it.bounds.width().toFloat() }
	}

	private fun default(text: String): Float {
		val paint = TextPaint(Paint.ANTI_ALIAS_FLAG)
		paint.textSize = TEXT_SIZE
		paint.typeface = Typeface.DEFAULT
		return paint.measureText(text)
	}

	private fun ink(activity: GpuiActivity, text: String): Float {
		val line = textNode(activity, text)
		val drawn = Bitmap.createBitmap(line.width, line.height, Bitmap.Config.ARGB_8888).also { line.draw(Canvas(it)) }
		val row = IntArray(drawn.width).also { drawn.getPixels(it, 0, drawn.width, 0, drawn.height / 2, drawn.width, 1) }
		return row.sumOf { (it ushr 24) / 255.0 }.toFloat() / text.length
	}

	private fun slant(activity: GpuiActivity, text: String): Int {
		val line = textNode(activity, text)
		val drawn = Bitmap.createBitmap(line.width, line.height, Bitmap.Config.ARGB_8888).also { line.draw(Canvas(it)) }
		fun left(y: Int) = (0 until drawn.width).firstOrNull { drawn.getPixel(it, y) ushr 24 >= 128 }
		val inked = (0 until drawn.height).filter { left(it) != null }
		return checkNotNull(left(inked.first() + 2)) - checkNotNull(left(inked.last() - 2))
	}

	private fun width(texts: List<Text>, text: String): Float = texts.first { it.text == text }.bounds.width().toFloat()

	private fun input(activity: Activity, hint: String): EditText =
		checkNotNull(input(activity.findViewById(android.R.id.content), hint)) { "the app shows no input with the hint $hint" }

	private fun input(view: View, hint: String): EditText? = when (view) {
		is EditText -> view.takeIf { it.hint?.toString() == hint }
		is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { input(view.getChildAt(it), hint) }
		else -> null
	}

	private companion object {
		const val SLACK = 2f

		private val app = InstrumentationRegistry.getInstrumentation().targetContext

		val TEXT_SIZE = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 20f, app.resources.displayMetrics)

		val AHEM = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
			textSize = TEXT_SIZE
			typeface = Typeface.Builder(app.assets, "fonts/Ahem.ttf").build()
		}

		val EM = AHEM.measureText("X")
	}
}
