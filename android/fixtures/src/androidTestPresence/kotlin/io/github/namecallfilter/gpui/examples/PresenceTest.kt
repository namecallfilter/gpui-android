package io.github.namecallfilter.gpui.examples

import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.animation.AnimationUtils
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView
import kotlin.math.abs
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PresenceTest {
	private lateinit var scale: String

	@Before
	fun rememberAnimations() {
		scale = shell("settings get global animator_duration_scale").trim()
	}

	@After
	fun restoreAnimations() {
		shell(if (scale == "null") "settings delete global animator_duration_scale" else "settings put global animator_duration_scale $scale")
	}

	@Test
	fun eachCardIsDrawnAsItIsFromTheFirstFrameOfAnActivity() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			// The activity that the test reads is made anew once the process has heard that animators are on.
			animations(scenario, on = true)
			scenario.recreate()
			val frames = ArrayList<List<Card>>()
			onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				content.viewTreeObserver.addOnPreDrawListener {
					frames.add(cards(activity).map { card(it) })
					true
				}
			}
			val added = added(scenario)
			awaitFrames(scenario, frames, 30)

			val shown = onActivity(scenario) { frames.filter { it.isNotEmpty() } }
			assertTrue("the cards are drawn: $shown", shown.isNotEmpty() && shown.last().size == minOf(added, SHOWN))
			assertTrue("each card is drawn as it is in each frame: $shown", shown.flatten().all { it.isAtRest() })
		}
	}

	@Test
	fun anAddedCardRisesAndFadesInFromRedToItsOwnBlue() {
		show(animations = true) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Add") }
			awaitFrame(scenario, frames) { it.card?.isAtRest() == true }

			val entering = onActivity(scenario) { frames.mapNotNull { it.card } }
			val first = entering.first()
			assertTrue("card $card starts from its entrance: $entering", first.alpha < 0.1f && abs(first.y - RISE) < 2f)
			assertTrue("card $card starts red: $entering", first.color.isNear(RED, 16))
			assertTrue(
				"card $card is drawn on its way: $entering",
				entering.count { it.alpha > 0.05f && it.alpha < 0.95f && it.y.isBetween(0f, RISE) } >= 5,
			)
			assertTrue(
				"card $card rises and fades in, frame after frame: $entering",
				entering.zipWithNext().all { (earlier, later) -> later.alpha >= earlier.alpha && later.y <= earlier.y },
			)
			assertTrue("the stripe of card $card has no transition to enter by: $entering", entering.all { it.stripe == WHITE })
		}
	}

	@Test
	fun anAddedCardEntersOnFramesWhileTheAppThreadIsBlocked() {
		show(animations = true) { scenario, frames, card ->
			val woken = woken(scenario)
			onActivity(scenario) { click(it, "Add and block") }
			texts(scenario) { texts -> texts.any { it.text == "Woken: ${woken + 1}" } }

			val blocked = onActivity(scenario) { frames.filter { it.woken == woken }.mapNotNull { it.card } }
			assertTrue("card $card is drawn on its way while the app is blocked: $blocked", blocked.count { it.alpha > 0.05f && it.alpha < 0.95f } >= 5)
			assertTrue("card $card gets where it goes while the app is blocked: $blocked", blocked.any { it.isAtRest() })
		}
	}

	@Test
	fun withAnimationsTurnedOffAnAddedCardIsDrawnAsItIsAtOnce() {
		show(animations = false) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Add") }
			awaitFrame(scenario, frames) { it.card != null }
			// Long enough for an entrance to be seen, if one were run.
			SystemClock.sleep(300)

			val shown = onActivity(scenario) { frames.mapNotNull { it.card } }
			assertTrue("card $card is drawn as it is in each frame: $shown", shown.all { it.isAtRest() })
		}
	}

	@Test
	fun aCardThatAFullRowDropsFallsAndFadesOutToRedWhereItWas() {
		leave(animations = true) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Add") }
			awaitGone(scenario, frames)

			val dropped = onActivity(scenario) { frames.dropWhile { it.inRow } }
			val exiting = dropped.filter { it.attached }.map { it.card }
			assertTrue("card $card is in no frame of the row once it is dropped: $dropped", dropped.none { it.inRow })
			assertTrue("card $card starts its exit where it was: $exiting", exiting.first().alpha > 0.9f && exiting.first().y < 2f)
			assertTrue(
				"card $card is drawn on its way: $exiting",
				exiting.count { it.alpha > 0.05f && it.alpha < 0.95f && it.y.isBetween(0f, RISE) } >= 5,
			)
			assertTrue(
				"card $card falls and fades out, frame after frame: $exiting",
				exiting.zipWithNext().all { (earlier, later) -> later.alpha <= earlier.alpha && later.y >= earlier.y },
			)
			assertTrue("card $card turns red: $exiting", exiting.last().color.isNear(RED, 32))
			assertTrue("the stripe in card $card is drawn in it while it exits: $exiting", exiting.all { it.stripe == WHITE })
			// Where it has fallen far enough that some of it above its stripe is below the card that takes its place.
			val drawn = dropped.filter { it.attached && it.card.alpha in 0.3f..0.5f }
			assertTrue(
				"the row draws card $card where it was, under the card that takes its place: $drawn",
				drawn.isNotEmpty() && drawn.none { it.under.isNear(GRAY, 16) },
			)
			assertTrue("the card after it takes its place at once: $dropped", dropped.all { it.nextLeft == 0 })
		}
	}

	@Test
	fun anUndoneCardFallsAndFadesOutWhereItWas() {
		leave(animations = true, newest = true) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Undo") }
			awaitGone(scenario, frames)

			val exiting = onActivity(scenario) { frames.dropWhile { it.inRow }.filter { it.attached }.map { it.card } }
			assertTrue(
				"card $card is drawn on its way: $exiting",
				exiting.count { it.alpha > 0.05f && it.alpha < 0.95f && it.y.isBetween(0f, RISE) } >= 5,
			)
			assertTrue(
				"card $card falls and fades out, frame after frame: $exiting",
				exiting.zipWithNext().all { (earlier, later) -> later.alpha <= earlier.alpha && later.y >= earlier.y },
			)
		}
	}

	@Test
	fun aCardUndoneWhileItEntersFallsAndFadesOutFromWhereItIs() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			animations(scenario, on = true)
			val card = added(scenario) + 1
			val frames = ArrayList<Undone>()
			onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				var view: View? = null
				var row: ViewGroup? = null
				var undone = false
				content.viewTreeObserver.addOnPreDrawListener {
					val shown = view ?: elementOrNull(activity, "Card $card")?.also {
						view = it
						row = it.parent as ViewGroup
					}
					if (shown != null) {
						val drawn = card(shown)
						val time = AnimationUtils.currentAnimationTimeMillis()
						frames.add(Undone(drawn, row!!.indexOfChild(shown) >= 0, shown.isAttachedToWindow, time))
						if (!undone && drawn.alpha >= 0.3f) {
							undone = true
							content.post { click(activity, "Undo") }
						}
					}
					true
				}
				click(activity, "Add")
			}
			awaitFrame(scenario, frames) { !it.attached }

			val shown = onActivity(scenario) { frames.toList() }
			val turned = shown.last { it.inRow }
			assertTrue("card $card is undone on its way in: $shown", turned.card.alpha < 0.8f && turned.card.y > 4f)
			val exiting = shown.dropWhile { it.inRow }.filter { it.attached }
			check(exiting.isNotEmpty()) { "card $card is drawn in no frame of its exit: $shown" }
			// The entrance runs on to the frame that the exit starts in, a frame after the last one drawn in the row, at
			// most as fast as its tween, which takes the card all the way in a second.
			val first = exiting.first()
			val seconds = (first.time - turned.time) / 1000f
			assertTrue(
				"card $card starts its exit where its entrance got it to: $shown",
				abs(first.card.alpha - turned.card.alpha) <= seconds + 0.02f &&
					abs(first.card.y - turned.card.y) <= RISE * seconds + 0.5f,
			)
			val cards = exiting.map { it.card }
			assertTrue(
				"card $card is drawn on its way out: $cards",
				cards.count { it.alpha > 0.05f && it.alpha < turned.card.alpha && it.y.isBetween(turned.card.y, RISE) } >= 5,
			)
			assertTrue(
				"card $card falls and fades out, frame after frame: $cards",
				cards.zipWithNext().all { (earlier, later) -> later.alpha <= earlier.alpha && later.y >= earlier.y },
			)
		}
	}

	@Test
	fun anExitWhoseIdIsReusedWhileItRunsRunsOn() {
		leave(animations = true) { scenario, frames, card ->
			onActivity(scenario) { activity ->
				// The nodes of the card that the second click adds take the ids that the dropped card's nodes had.
				// Asked from the test's thread, the second click came only once the exit had ended.
				val content = activity.findViewById<View>(android.R.id.content)
				content.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
					override fun onPreDraw(): Boolean {
						if (frames.lastOrNull()?.inRow == false) {
							content.viewTreeObserver.removeOnPreDrawListener(this)
							content.post { click(activity, "Add") }
						}
						return true
					}
				})
				click(activity, "Add")
			}
			awaitFrame(scenario, frames) { it.later?.isAtRest() == true }
			awaitGone(scenario, frames)

			val both = onActivity(scenario) { frames.filter { it.attached && !it.inRow && it.later != null } }
			assertTrue("the card added second is drawn while card $card exits: $frames", both.isNotEmpty())

			val exiting = onActivity(scenario) { frames.filter { !it.inRow && it.attached }.map { it.card } }
			assertTrue(
				"card $card falls and fades out, frame after frame, through the render that reuses its ids: $exiting",
				exiting.zipWithNext().all { (earlier, later) -> later.alpha <= earlier.alpha && later.y >= earlier.y },
			)
			assertTrue("card $card gets where its exit goes: $exiting", exiting.last().alpha < 0.1f)
			val later = onActivity(scenario) { frames.mapNotNull { it.later } }
			assertTrue("the card added then enters from its own entrance: $later", later.first().alpha < 0.1f && later.first().color.isNear(RED, 16))
		}
	}

	@Test
	fun aCardExitsOnFramesWhileTheAppThreadIsBlocked() {
		leave(animations = true) { scenario, frames, card ->
			val woken = woken(scenario)
			onActivity(scenario) { click(it, "Add and block") }
			texts(scenario) { texts -> texts.any { it.text == "Woken: ${woken + 1}" } }

			val blocked = onActivity(scenario) { frames.filter { it.woken == woken && !it.inRow } }
			assertTrue(
				"card $card is drawn on its way while the app is blocked: $blocked",
				blocked.count { it.attached && it.card.alpha > 0.05f && it.card.alpha < 0.95f } >= 5,
			)
			assertTrue("card $card ends its exit while the app is blocked: $blocked", blocked.any { !it.attached })
		}
	}

	@Test
	fun withAnimationsTurnedOffADroppedCardGoesAtOnce() {
		leave(animations = false) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Add") }
			awaitFrame(scenario, frames) { !it.inRow }

			val dropped = onActivity(scenario) { frames.dropWhile { it.inRow } }
			assertTrue("card $card is drawn in no frame once it is dropped: $dropped", dropped.none { it.attached })
		}
	}

	@Test
	fun withAnimationsTurnedOffAnUndoneCardGoesAtOnce() {
		leave(animations = false, newest = true) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Undo") }
			awaitFrame(scenario, frames) { !it.inRow }

			val undone = onActivity(scenario) { frames.dropWhile { it.inRow } }
			assertTrue("card $card is drawn in no frame once it is undone: $undone", undone.none { it.attached })
		}
	}

	@Test
	fun aCardsBadgeGoesAtOnceWhileTheCardExits() {
		leave(animations = true) { scenario, frames, card ->
			onActivity(scenario) { click(it, "Add") }
			awaitGone(scenario, frames)

			val dropped = onActivity(scenario) { frames.dropWhile { it.inRow } }
			assertTrue("card $card is drawn for its exit: $dropped", dropped.count { it.attached } >= 5)
			assertTrue("the badge of card $card is drawn in no frame once the card is dropped: $dropped", dropped.none { it.badge })
		}
	}

	@Test
	fun aHiddenNoteFadesOutWhereItWas() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			animations(scenario, on = true)
			if (onActivity(scenario) { elementOrNull(it, "A note") } != null) {
				onActivity(scenario) { click(it, "Note") }
				texts(scenario) { texts -> texts.none { it.text == "A note" } }
			}
			onActivity(scenario) { click(it, "Note") }
			texts(scenario) { texts -> texts.any { it.text == "A note" } }
			val frames = ArrayList<Note>()
			val note = onActivity(scenario) { activity ->
				// The box that holds the text, in the overlay's content, in the overlay.
				val note = element(activity, "A note").parent.parent as View
				val layer = note.parent as ViewGroup
				activity.findViewById<View>(android.R.id.content).viewTreeObserver.addOnPreDrawListener {
					frames.add(Note(note.alpha, layer.indexOfChild(note) >= 0, note.isAttachedToWindow))
					true
				}
				click(activity, "Note")
				note
			}
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (onActivity(scenario) { note.isAttachedToWindow }) {
				check(SystemClock.uptimeMillis() < deadline) { "the note is drawn still: ${onActivity(scenario) { frames.takeLast(5) }}" }
				SystemClock.sleep(16)
			}

			val fading = onActivity(scenario) { frames.dropWhile { it.inLayer }.filter { it.attached } }
			assertTrue("the note takes no touch while it fades out: $fading", fading.none { it.inLayer })
			assertTrue("the note is drawn on its way: $fading", fading.count { it.alpha > 0.05f && it.alpha < 0.95f } >= 5)
			assertTrue(
				"the note fades out, frame after frame: $fading",
				fading.zipWithNext().all { (earlier, later) -> later.alpha <= earlier.alpha },
			)
		}
	}

	private data class Card(val alpha: Float, val y: Float, val color: Int, val stripe: Int) {
		fun isAtRest(): Boolean = alpha == 1f && y == 0f && color == BLUE
	}

	private data class Shown(val card: Card?, val woken: Int)

	private data class Left(
		val card: Card,
		val inRow: Boolean,
		val attached: Boolean,
		val under: Int,
		val badge: Boolean,
		val nextLeft: Int,
		val later: Card?,
		val woken: Int,
	)

	private data class Undone(val card: Card, val inRow: Boolean, val attached: Boolean, val time: Long)

	private data class Note(val alpha: Float, val inLayer: Boolean, val attached: Boolean)

	private fun leave(
		animations: Boolean,
		newest: Boolean = false,
		check: (ActivityScenario<GpuiActivity>, MutableList<Left>, Int) -> Unit,
	) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			animations(scenario, animations)
			var added = added(scenario)
			while (added < SHOWN) {
				onActivity(scenario) { click(it, "Add") }
				added++
				texts(scenario) { texts -> texts.any { it.text == "Added: $added" } }
			}
			val number = if (newest) added else added - SHOWN + 1
			val deadline = SystemClock.uptimeMillis() + 10_000
			while (!onActivity(scenario) { card(element(it, "Card $number")).isAtRest() }) {
				check(SystemClock.uptimeMillis() < deadline) { "card $number does not come to rest" }
				SystemClock.sleep(16)
			}
			val frames = ArrayList<Left>()
			onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				val view = element(activity, "Card $number")
				val next = element(activity, "Card ${if (newest) number - 1 else number + 1}")
				val badge = element(activity, "Badge $number")
				val row = view.parent as ViewGroup
				content.viewTreeObserver.addOnPreDrawListener {
					val shown = card(view)
					frames.add(
						Left(
							card = shown,
							inRow = row.indexOfChild(view) >= 0,
							attached = view.isAttachedToWindow,
							under = Drawn(row).at(20, (SIZE + (shown.y - STRIPE) / 2).toInt()),
							badge = badge.isAttachedToWindow,
							nextLeft = next.left,
							later = elementOrNull(activity, "Card ${number + SHOWN + 1}")?.let(::card),
							woken = wokenCount(activity),
						),
					)
					true
				}
			}
			check(scenario, frames, number)
		}
	}

	private fun awaitGone(scenario: ActivityScenario<GpuiActivity>, frames: List<Left>) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (onActivity(scenario) { frames.lastOrNull()?.attached != false }) {
			check(SystemClock.uptimeMillis() < deadline) { "the card is drawn still: ${onActivity(scenario) { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	private fun show(animations: Boolean, check: (ActivityScenario<GpuiActivity>, MutableList<Shown>, Int) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val card = added(scenario) + 1
			animations(scenario, animations)
			val frames = ArrayList<Shown>()
			onActivity(scenario) { activity ->
				val content = activity.findViewById<View>(android.R.id.content)
				content.viewTreeObserver.addOnPreDrawListener {
					val shown = elementOrNull(activity, "Card $card")?.let(::card)
					frames.add(Shown(shown, wokenCount(activity)))
					true
				}
			}
			check(scenario, frames, card)
		}
	}

	private fun card(view: View): Card {
		val density = view.resources.displayMetrics.density
		val drawn = Drawn(view)
		return Card(view.alpha, view.translationY / density, drawn.at(20, 20), drawn.at(20, 36))
	}

	private fun cards(activity: GpuiActivity): List<View> {
		val first = gpuiViewOrNull(activity)?.inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
			?.firstOrNull { it.text?.startsWith("Card ") == true } ?: return emptyList()
		val row = first.host.parent as? ViewGroup ?: return emptyList()
		return (0 until row.childCount).map { row.getChildAt(it) }
	}

	private fun wokenCount(activity: GpuiActivity): Int =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_TEXT)
			.first { it.text?.startsWith("Woken: ") == true }.text!!.removePrefix("Woken: ").toInt()

	private fun added(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { texts -> texts.any { it.text.startsWith("Added: ") } }
			.first { it.text.startsWith("Added: ") }.text.removePrefix("Added: ").toInt()

	private fun woken(scenario: ActivityScenario<GpuiActivity>): Int =
		texts(scenario) { true }.first { it.text.startsWith("Woken: ") }.text.removePrefix("Woken: ").toInt()

	private fun <T> awaitFrame(scenario: ActivityScenario<GpuiActivity>, frames: List<T>, shows: (T) -> Boolean) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (!onActivity(scenario) { frames.lastOrNull()?.let(shows) == true }) {
			check(SystemClock.uptimeMillis() < deadline) { "no frame showed it: ${onActivity(scenario) { frames.takeLast(5) }}" }
			SystemClock.sleep(16)
		}
	}

	private fun awaitFrames(scenario: ActivityScenario<GpuiActivity>, frames: List<*>, count: Int) {
		val deadline = SystemClock.uptimeMillis() + 10_000
		while (onActivity(scenario) { frames.size } < count) {
			check(SystemClock.uptimeMillis() < deadline) { "only ${onActivity(scenario) { frames.size }} frames were drawn" }
			// Something must ask for frames, as no motion does.
			onActivity(scenario) { it.findViewById<View>(android.R.id.content).invalidate() }
			SystemClock.sleep(16)
		}
	}

	private fun find(view: View, wanted: (View) -> Boolean): View? = when {
		wanted(view) -> view
		view is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it), wanted) }
		else -> null
	}

	private fun View.text(): String? = createAccessibilityNodeInfo().text?.toString()

	private fun Float.isBetween(a: Float, b: Float): Boolean = this > minOf(a, b) + 0.5f && this < maxOf(a, b) - 0.5f

	private fun Int.isNear(other: Int, tolerance: Int): Boolean =
		listOf(16, 8, 0).all { abs((this shr it and 0xff) - (other shr it and 0xff)) <= tolerance }

	private companion object {
		const val RISE = 24f

		const val SIZE = 40

		const val STRIPE = 8

		const val SHOWN = 5

		val RED = 0xffc03030.toInt()
		val BLUE = 0xff3b6ea5.toInt()
		val GRAY = 0xffdddddd.toInt()
		val WHITE = 0xffffffff.toInt()
	}
}
