package io.github.namecallfilter.gpui.examples

import android.accessibilityservice.AccessibilityService
import android.app.Activity
import android.content.Context
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.PlaybackState
import android.os.SystemClock
import android.view.View
import android.view.View.MeasureSpec
import android.view.ViewGroup
import android.widget.TextView
import androidx.media3.common.PlaybackException
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.Stage
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs
import kotlin.math.roundToInt

@RunWith(AndroidJUnit4::class)
class VideoTest {
	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun theVideoPlaysInTheViewThatTheAppsFactoryMakes() {
		show { scenario ->
			showsTheVideo(scenario, LARGE)
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun aChangeInTheAppsStateResizesTheViewAndTheVideoFillsIt() {
		show { scenario ->
			toggle(scenario, "Shrink", "Grow")
			showsTheVideo(scenario, SMALL)
			toggle(scenario, "Grow", "Shrink")
			showsTheVideo(scenario, LARGE)
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun aNewActivityHasTheFactoryMakeTheViewAgainAndItShowsTheVideo() {
		show { scenario ->
			val before = onActivity(scenario) { player(it) }

			scenario.recreate()

			shown(scenario, "Shrink")
			val (activity, after) = onActivity(scenario) { it to player(it) }
			assertNotSame(before, after)
			assertSame(activity, after.context)
			showsTheVideo(scenario, LARGE)
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun aHostThatGoesWithABatchOutstandingIsFollowedByOneThatMakesTheViewAtItsNewSize() {
		show { scenario ->
			onActivity(scenario) { activity ->
				click(activity, "Shrink")
				// The app thread makes and sends the batch that shrinks the video well within this,
				// while the main thread, which applies batches, is held here until the host goes.
				SystemClock.sleep(500)
				val host = host(activity)
				(host.parent as ViewGroup).removeView(host)
			}

			scenario.recreate()

			shown(scenario, "Grow")
			showsTheVideo(scenario, SMALL)
		}
	}

	@Test
	fun aViewThatNothingSizesIsAsLargeAsItMeasuresAndIsMeasuredAgainWhenWhatItShowsChanges() {
		show { scenario ->
			awaitAsLargeAsItMeasures(scenario)

			onActivity(scenario) { caption(it).text = "${VideoApp.CAPTION} too" }

			awaitAsLargeAsItMeasures(scenario)
		}
	}

	@Test
	fun aViewThatAsksForALayoutAsItIsMeasuredIsMeasuredWithTheNodesAroundIt() {
		GpuiView.registerNativeView("caption", ::AskingCaption)
		try {
			show { scenario ->
				awaitAsLargeAsItMeasures(scenario)

				// The caption is measured again in the room that the narrower host leaves it, without
				// having asked for a layout.
				val narrower = onActivity(scenario) { activity ->
					val host = host(activity)
					val width = host.width * 9 / 10
					host.layoutParams = host.layoutParams.apply { this.width = width }
					width
				}

				await(scenario) { host(it).width == narrower }
				awaitAsLargeAsItMeasures(scenario)
			}
		} finally {
			GpuiView.registerNativeView("caption", VideoApp::caption)
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun aViewThatAnotherFactoryMakesTakesTheVideosPlaceAndIsAsHighAsItMeasuresAtTheWidthTheAppGivesIt() {
		show { scenario ->
			toggle(scenario, "Poster", "Video")

			await(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				val poster = findIn(content) { it.contentDescription == VideoApp.POSTER } ?: return@await false
				val density = poster.resources.displayMetrics.density
				findIn(content) { it is PlayerView } == null &&
					abs(poster.width - LARGE * density) <= 1 && abs(poster.height - poster.width * 9 / 16f) <= 1
			}

			toggle(scenario, "Video", "Poster")
			showsTheVideo(scenario, LARGE)
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun aFrameThatTheAppPutsAroundTheVideoTakesItsRoomFromTheVideosView() {
		show { scenario ->
			toggle(scenario, "Frame", "Unframe")
			awaitFramedBy(scenario, FRAME)
			toggle(scenario, "Unframe", "Frame")
			showsTheVideo(scenario, LARGE)
		}
	}

	private fun awaitFramedBy(scenario: ActivityScenario<GpuiActivity>, frame: Int) {
		await(scenario) { activity ->
			val video = player(activity)
			val slot = video.parent as View
			val density = video.resources.displayMetrics.density
			val inset = frame * density
			abs(slot.width - LARGE * density) <= 1 && abs(slot.height - slot.width * 9 / 16f) <= 1 &&
				abs(video.left - inset) <= 1 && abs(video.top - inset) <= 1 &&
				abs(slot.width - video.right - inset) <= 1 && abs(slot.height - video.bottom - inset) <= 1
		}
	}

	@Test
	fun aViewThatTheAppChangesAfterItsHostHasGoneLeavesTheNextHostToShowTheApp() {
		show { scenario ->
			onActivity(scenario) { activity ->
				val caption = caption(activity)
				val host = host(activity)
				(host.parent as ViewGroup).removeView(host)
				caption.text = "${VideoApp.CAPTION}, which the app changed"
			}

			scenario.recreate()

			shown(scenario, "Shrink")
			awaitAsLargeAsItMeasures(scenario)
		}
	}

	private class AskingCaption(context: Context) : TextView(context) {
		init {
			text = VideoApp.CAPTION
		}

		override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
			super.onMeasure(widthMeasureSpec, heightMeasureSpec)
			requestLayout()
		}
	}

	@Test
	fun focusOnTheCaptionIsFocusOnItsElement() {
		show { scenario ->
			leaveTouchMode(scenario)
			shown(scenario, "Caption: not focused")
			scenario.onActivity { assertTrue("the caption takes focus", caption(it).requestFocus()) }
			shown(scenario, "Caption: focused")
			scenario.onActivity { caption(it).clearFocus() }
			shown(scenario, "Caption: not focused")
		}
	}

	@Test
	fun theAppsFocusGoesToTheCaptionAndAKeyPassesOverTheSlotThatHoldsIt() {
		show { scenario ->
			leaveTouchMode(scenario)
			shown(scenario, "Caption: not focused")
			onActivity(scenario) { click(it, "Focus caption") }
			shown(scenario, "Caption: focused")
			scenario.onActivity { activity ->
				val caption = caption(activity)
				assertTrue("the caption has focus", caption.isFocused)
				val stops = ArrayList<View>()
				host(activity).addFocusables(stops, View.FOCUS_FORWARD, View.FOCUSABLES_ALL)
				assertTrue("a key can focus the caption", caption in stops)
				assertFalse("a key passes over the slot that holds it", caption.parent as View in stops)
			}
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun theVideoPlaysOnAloneInPictureInPictureAndTheAppComesBackWhole() {
		val instrumentation = InstrumentationRegistry.getInstrumentation()
		var customized: Activity? = null
		instrumentation.runOnMainSync { GpuiHost.customizePictureInPicture = { _, activity -> customized = activity } }
		try {
			show { scenario ->
				val video = onActivity(scenario) { player(it) }

				onActivity(scenario) { click(it, "Pop out") }

				fillsPictureInPicture(scenario)
				assertSame("the video keeps its view", video, onActivity(scenario) { player(it) })
				assertSame("the Android code sets up the window for the Activity", onActivity(scenario) { it }, customized)

				comeBack()
				shown(scenario, "Shrink")
				showsTheVideo(scenario, LARGE)
			}
		} finally {
			instrumentation.runOnMainSync { GpuiHost.customizePictureInPicture = { _, _ -> } }
		}
	}

	@EmulatorOnly(Needs.VIDEO_AND_WEB)
	@Test
	fun leavingTheAppGoesIntoPictureInPictureOnlyWhileTheAppAsksForThatAndTheVideoPlays() {
		show { scenario ->
			val activity = onActivity(scenario) { it }
			val staysOnLeaving = {
				leave()
				awaitStage(activity, Stage.STOPPED)
				assertFalse("the app is left", activity.isInPictureInPictureMode)
				comeBack()
			}
			staysOnLeaving()
			shown(scenario, "Pop out on leaving")

			toggle(scenario, "Pop out on leaving", "Stay on leaving")
			toggle(scenario, "Pause", "Play")
			staysOnLeaving()
			shown(scenario, "Stay on leaving")

			toggle(scenario, "Play", "Pause")
			leave()
			fillsPictureInPicture(scenario)

			comeBack()
			shown(scenario, "Stay on leaving")
		}
	}

	@Test
	fun androidIsToldOfTheVideoAndItsMediaControlsControlIt() {
		show { scenario ->
			val (session, player) = awaitValue(scenario) { activity ->
				val player = player(activity).player ?: return@awaitValue null
				GpuiHost.mediaSessionToken?.let { MediaController(activity.applicationContext, it) to player }
			}
			val state = { session.playbackState?.state }
			await(scenario) {
				val metadata = session.metadata
				metadata?.getString(MediaMetadata.METADATA_KEY_TITLE) == "Quadrants" &&
					metadata.getLong(MediaMetadata.METADATA_KEY_DURATION) == player.duration && state() == PlaybackState.STATE_PLAYING
			}
			val artwork = awaitValue(scenario) { session.metadata?.getBitmap(MediaMetadata.METADATA_KEY_ART) }
			assertEquals("the artwork that the app has in memory", ARTWORK, artwork.getPixel(artwork.width / 2, artwork.height / 2))
			val context = InstrumentationRegistry.getInstrumentation().targetContext
			assertEquals("what the Android code sets up", VideoApp.opensApp(context), session.sessionActivity)

			session.transportControls.pause()
			shown(scenario, "Play")
			await(scenario) { !player.isPlaying && state() == PlaybackState.STATE_PAUSED }

			val middle = onActivity(scenario) { player.duration / 2 }
			session.transportControls.seekTo(middle)
			await(scenario) { player.currentPosition == middle && session.playbackState?.position == middle }

			session.transportControls.play()
			shown(scenario, "Pause")
			await(scenario) { player.isPlaying && state() == PlaybackState.STATE_PLAYING }
		}
	}

	// The app opens the player, seeks it and shows it in one turn: the host is given the view's batch before it opens the
	// player, and the seek before the player's stream starts.
	@Test
	fun aPlayerThatTheAppOpensAndSeeksInOneTurnShowsInTheViewWhereItSeeked() {
		show { scenario ->
			val closed = awaitValue(scenario) { player(it).player }
			onActivity(scenario) { click(it, "Reopen at 1 s") }
			shown(scenario, "Play")
			await(scenario) { activity ->
				val player = player(activity).player
				player != null && player !== closed && !player.playWhenReady && player.currentPosition == REOPENED_AT
			}
			shown(scenario, "Ready")
		}
	}

	@Test
	fun aPlayerThatCannotReadItsVideoTellsTheAppWhyAndAnotherPlaysAfterIt() {
		show { scenario ->
			onActivity(scenario) { click(it, "Open missing") }
			shown(scenario, "Error ${PlaybackException.ERROR_CODE_IO_FILE_NOT_FOUND}")
			onActivity(scenario) { click(it, "Reopen at 1 s") }
			shown(scenario, "Ready")
		}
	}

	@Test
	fun aStreamPlaysTheQualityThatTheAppPicksAndThenItsAudioAndTellsTheAppOfItsId3Tags() {
		show { scenario ->
			onActivity(scenario) { click(it, "Open stream") }
			shown(scenario, "Plays 72p or 144p")
			val player = awaitValue(scenario) { player(it).player as ExoPlayer? }
			await(scenario) { player.isPlaying && player.isCurrentMediaItemSeekable }
			shown(scenario, *Array(SEGMENTS) { "Segment $it" })

			onActivity(scenario) { click(it, "Smallest") }
			shown(scenario, "Plays 72p")
			await(scenario) { player.videoFormat?.height == 72 }

			onActivity(scenario) { click(it, "Audio only") }
			shown(scenario, "Plays no video")
			await(scenario) { player.isPlaying && player.videoFormat == null && player.audioFormat != null }

			onActivity(scenario) { click(it, "Reopen at 1 s") }
			shown(scenario, "Ready")
		}
	}

	private fun fillsPictureInPicture(scenario: ActivityScenario<GpuiActivity>) {
		val (width, height) = awaitValue(scenario) { activity ->
			val window = activity.window.decorView
			val video = player(activity)
			val density = video.resources.displayMetrics.density
			((video.width / density).toInt() to (video.height / density).toInt()).takeIf {
				activity.isInPictureInPictureMode && video.player?.isPlaying == true &&
					video.width == window.width && abs(video.height - window.height) <= 1 &&
					abs(window.height - window.width * 9 / 16f) <= 1
			}
		}
		awaitShown(scenario, RED, width / 4, height / 4, ENCODED) { player(it) }
		awaitShown(scenario, GREEN, width * 3 / 4, height / 4, ENCODED) { player(it) }
		awaitShown(scenario, BLUE, width / 4, height * 3 / 4, ENCODED) { player(it) }
		awaitShown(scenario, YELLOW, width * 3 / 4, height * 3 / 4, ENCODED) { player(it) }
	}

	private fun leave() {
		InstrumentationRegistry.getInstrumentation().uiAutomation.performGlobalAction(AccessibilityService.GLOBAL_ACTION_HOME)
	}

	private fun comeBack() {
		val context = InstrumentationRegistry.getInstrumentation().targetContext
		shell(
			"am start --activity-single-top -a android.intent.action.MAIN -c android.intent.category.LAUNCHER " +
				"-n ${context.packageName}/${GpuiActivity::class.java.name}",
		)
	}

	private fun show(check: (ActivityScenario<GpuiActivity>) -> Unit) {
		// A test can leave the device out of touch mode and the app with the caption focused, which the
		// next host focuses again. In touch mode the caption cannot take focus, so the app hears that
		// nothing has.
		InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val start = listOf(
				"Shrink" to "Grow",
				"Poster" to "Video",
				"Frame" to "Unframe",
				"Pause" to "Play",
				"Pop out on leaving" to "Stay on leaving",
			)
			for ((label, otherwise) in start) {
				if (shown(scenario, label, otherwise) == otherwise) toggle(scenario, otherwise, label)
			}
			check(scenario)
		}
	}

	// Hidden Media3 player control texts are never laid out, so Screen.texts() would time out.
	private fun shown(scenario: ActivityScenario<GpuiActivity>, vararg labels: String): String = awaitValue(scenario) { activity ->
		labels.firstOrNull { label ->
			activity.hasWindowFocus() && textNodeOrNull(activity, label)?.isLaidOut == true
		}
	}

	private fun toggle(scenario: ActivityScenario<GpuiActivity>, label: String, then: String) {
		onActivity(scenario) { click(it, label) }
		shown(scenario, then)
	}

	private fun showsTheVideo(scenario: ActivityScenario<GpuiActivity>, width: Int) {
		await(scenario) { activity ->
			val player = player(activity)
			val density = player.resources.displayMetrics.density
			abs(player.width - width * density) <= 1 && abs(player.height - player.width * 9 / 16f) <= 1 && player.player?.isPlaying == true
		}
		val height = width * 9 / 16
		awaitShown(scenario, RED, 2, 2, ENCODED) { player(it) }
		awaitShown(scenario, GREEN, width - 3, 2, ENCODED) { player(it) }
		awaitShown(scenario, BLUE, 2, height - 3, ENCODED) { player(it) }
		awaitShown(scenario, YELLOW, width - 3, height - 3, ENCODED) { player(it) }
	}

	private fun awaitAsLargeAsItMeasures(scenario: ActivityScenario<GpuiActivity>) {
		await(scenario) { activity ->
			val caption = caption(activity)
			val measured = TextView(activity)
			measured.text = caption.text
			val unspecified = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED)
			measured.measure(unspecified, unspecified)
			val slot = caption.parent as View
			val density = caption.resources.displayMetrics.density
			val across = (CAPTION_PADDING_ACROSS * density).roundToInt()
			val down = (CAPTION_PADDING_DOWN * density).roundToInt()
			caption.left == across && caption.top == down &&
				caption.width == measured.measuredWidth && caption.height == measured.measuredHeight &&
				caption.measuredWidth == caption.width && caption.measuredHeight == caption.height &&
				slot.width == caption.width + 2 * across && slot.height == caption.height + 2 * down
		}
	}

	private fun await(scenario: ActivityScenario<GpuiActivity>, done: (GpuiActivity) -> Boolean) {
		awaitValue(scenario) { activity -> Unit.takeIf { done(activity) } }
	}

	private fun <T : Any> awaitValue(scenario: ActivityScenario<GpuiActivity>, read: (GpuiActivity) -> T?): T {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (true) {
			onActivity(scenario, read)?.let { return it }
			check(SystemClock.uptimeMillis() < deadline) { "the app's views did not settle as expected" }
			SystemClock.sleep(16)
		}
	}

	private fun host(activity: GpuiActivity): GpuiView = find(activity.findViewById(android.R.id.content)) { true }

	private fun player(activity: GpuiActivity): PlayerView = find(activity.findViewById(android.R.id.content)) { true }

	private fun caption(activity: GpuiActivity): TextView =
		find(activity.findViewById(android.R.id.content)) { it.text.startsWith(VideoApp.CAPTION) }

	private inline fun <reified T : View> find(root: View, crossinline matches: (T) -> Boolean): T =
		checkNotNull(findIn(root) { it is T && matches(it) } as T?) { "the app shows no ${T::class.simpleName} as expected" }

	private fun findIn(view: View, matches: (View) -> Boolean): View? {
		if (matches(view)) return view
		if (view !is ViewGroup) return null
		return (0 until view.childCount).firstNotNullOfOrNull { findIn(view.getChildAt(it), matches) }
	}

	private companion object {
		const val LARGE = 240
		const val SMALL = 200

		const val ENCODED = 40

		const val CAPTION_PADDING_ACROSS = 16
		const val CAPTION_PADDING_DOWN = 8

		const val FRAME = 8

		const val REOPENED_AT = 1000L

		const val SEGMENTS = 12

		val RED = 0xffff0000.toInt()
		val GREEN = 0xff00ff00.toInt()
		val BLUE = 0xff0000ff.toInt()
		val YELLOW = 0xffffff00.toInt()
		val ARTWORK = 0xffe67e22.toInt()
	}
}
