package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.graphics.drawable.Animatable
import android.view.View
import android.view.ViewGroup
import android.view.ViewParent
import android.widget.ImageView
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import coil3.DrawableImage
import coil3.EventListener
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.network.httpHeaders
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiHost
import io.github.namecallfilter.gpui.GpuiView
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.SocketException
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ImagesTest {
	@Before
	fun forgetLoads() {
		Loads.animated.clear()
		heard.clear()
		// Coil keeps what a test served for the tests after it.
		SingletonImageLoader.get(InstrumentationRegistry.getInstrumentation().targetContext).run {
			memoryCache?.clear()
			diskCache?.clear()
		}
	}

	@Test
	fun anImageWithNoSizeOfItsOwnHasADpForEachOfItsPixels() {
		val size = read { images -> Size(images[NATURAL]) }
		assertDp(40, 20, size)
	}

	@Test
	fun anImageWithAWidthOrAHeightKeepsItsRatio() {
		val (wide, low) = read { images -> Size(images[WIDE]) to Size(images[LOW]) }
		assertDp(80, 40, wide)
		assertDp(20, 10, low)
	}

	@Test
	fun anImageInGrayHasNoColor() {
		val red = read { images -> Drawn(images[GRAY]).at(5, 10) }
		assertTrue("the red of the flag is drawn as ${Integer.toHexString(red)}", isGray(red))
	}

	@Test
	fun anImageThatCannotBeLoadedShowsNothingAndTakesNoRoom() {
		assertDp(0, 0, read { images -> Size(images[MISSING]) })
	}

	@EmulatorOnly(Needs.ANDROID_FILES)
	@Test
	fun anImageAtAPathIsLoadedFromTheFileThere() {
		val (size, red) = read { images -> Size(images[SAVED]) to Drawn(images[SAVED]).at(5, 10) }
		assertDp(40, 20, size)
		assertEquals(Color.RED, red)
	}

	@Test
	fun anImageAtAnHttpUriIsLoadedOverTheNetwork() {
		whileServed(8317) {
			val (size, red) = read { images -> Size(images[SERVED]) to Drawn(images[SERVED]).at(5, 10) }
			assertDp(40, 20, size)
			assertEquals(Color.RED, red)
		}
	}

	@Test
	fun anImageThatTheAppHasInMemoryIsShownAsOneThatIsLoaded() {
		val (size, colors) = read { images -> Size(images[IN_MEMORY]) to Drawn(images[IN_MEMORY]).at(5 to 10, 20 to 10) }
		assertDp(40, 20, size)
		assertEquals(listOf(Color.RED, Color.BLUE), colors)
	}

	@Test
	fun anImageIsKeptUnlessItsCachePolicyIsNone() {
		whileServed(8317) {
			whileServed(8318) {
				val shown = read { images -> listOf(SERVED, REPLACED).map { Drawn(images[it]).at(5, 10) } }
				assertEquals(listOf(Color.RED, Color.RED), shown)
			}
		}
		assertEquals("in memory and on disk", listOf(true, true), kept(8317))
		assertEquals("in memory and on disk", listOf(false, false), kept(8318))
	}

	@Test
	fun anImageThatIsLoadedAheadIsKeptForWhenItIsShown() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::loaded) { true }
			assertEquals("in memory and on disk", listOf(false, false), kept(8317))
			whileServed(8317) {
				tap(image(scenario, PRESSED))
				await("the image to be loaded ahead") { kept(8317) == listOf(true, true) }
				tap(image(scenario, PRESSED))
				texts(scenario, ::loaded) { presses(it) % 2 == 0 }
			}
		}
		assertDp(40, 20, read { images -> Size(images[SERVED]) })
	}

	@Test
	fun anImageOfTheAppsAssetsIsShownAsOneThatIsLoaded() {
		val (size, colors) = read { images -> Size(images[EMBEDDED]) to Drawn(images[EMBEDDED]).at(5 to 10, 20 to 10) }
		assertDp(40, 20, size)
		assertEquals(listOf(Color.RED, Color.BLUE), colors)
	}

	@Test
	fun anImageIsAskedForWithItsHeadersAndThoseOfItsRequestOptionsAgainWhenItsRetryKeyChanges() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::loaded) { texts -> texts.any { it.text == "Failed" } }
			whileServed(8317) {
				tap(image(scenario, ASKED))
				texts(scenario, ::loaded) { texts -> texts.any { it.text == "Loaded 40 by 20" } }
			}
		}
		val asked = heard.filter { it.startsWith("GET /asked.png ") }
		assertEquals("the image is asked for once it is retried", 1, asked.size)
		assertTrue("the request has the image's header in $heard", heard.any { it.equals("X-Flag: red", ignoreCase = true) })
		assertTrue("the request has the header of its options in $heard", heard.any { it.equals("X-Option: blue", ignoreCase = true) })
	}

	private fun kept(port: Int): List<Boolean> {
		val uri = "http://127.0.0.1:$port/flag.png"
		val loader = SingletonImageLoader.get(InstrumentationRegistry.getInstrumentation().targetContext)
		val onDisk = loader.diskCache!!.openSnapshot(uri)?.use { true } ?: false
		return listOf(loader.memoryCache!!.keys.any { it.key == uri }, onDisk)
	}

	@Test
	fun anotherElementTakesThePlaceOfAnImageUntilItIsLoaded() {
		val answer = CountDownLatch(1)
		whileServed(8318, answer) {
			ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
				awaitReplaced(scenario, 30, Color.BLUE)
				answer.countDown()
				awaitReplaced(scenario, 40, Color.RED)
			}
		}
	}

	@Test
	fun anotherElementTakesThePlaceOfAnImageThatCannotBeLoaded() {
		ActivityScenario.launch(GpuiActivity::class.java).use { awaitReplaced(it, 20, GREEN) }
	}

	@Test
	fun anImageIsFittedToItsElementAsItsStyleSays() {
		val drawn = read { images ->
			listOf(FILLS, CONTAINED, COVERS, AS_IT_IS, SCALED_DOWN, NOT_SCALED_UP, CONTAINED_BY_A_LARGER_ELEMENT).map { Drawn(images[it]) }
		}
		val (fills, contained, covers, asItIs) = drawn
		val (scaledDown, notScaledUp, containedByALargerElement) = drawn.drop(4)

		assertEquals("the flag is stretched to the height of the square", listOf(Color.RED, Color.BLUE, Color.RED), fills.at(5 to 2, 20 to 2, 5 to 38))
		assertEquals(
			"the flag is as wide as the square, in its middle",
			listOf(CLEAR, Color.RED, Color.BLUE, CLEAR),
			contained.at(5 to 2, 5 to 20, 20 to 20, 5 to 38),
		)
		assertEquals(
			"the flag is as high as the square, which shows the middle of it",
			listOf(Color.BLUE, Color.BLUE, Color.BLUE),
			covers.at(2 to 2, 5 to 20, 38 to 38),
		)
		assertEquals(
			"the flag is at its own size from the top left corner, and cut to its element",
			listOf(Color.RED, Color.RED, Color.BLUE),
			asItIs.at(5 to 2, 5 to 18, 15 to 10),
		)
		assertEquals(
			"the flag is half its size in an element half as wide as it",
			listOf(CLEAR, Color.RED, Color.BLUE, CLEAR),
			scaledDown.at(2 to 2, 2 to 10, 10 to 10, 2 to 18),
		)
		assertEquals(
			"the flag is at its own size in the middle of a larger element",
			listOf(CLEAR, Color.RED, Color.BLUE, CLEAR),
			notScaledUp.at(5 to 20, 15 to 20, 30 to 20, 30 to 5),
		)
		assertEquals(
			"the flag is as wide as a larger element that contains it",
			listOf(Color.RED, Color.RED, Color.BLUE, CLEAR),
			containedByALargerElement.at(5 to 20, 5 to 7, 30 to 20, 30 to 2),
		)
	}

	@Test
	fun anImageThatShowsAPartOfItsImageTakesThePartsSizeAndFitsThePartToItsElement() {
		val (sizes, drawn) = read { images ->
			listOf(PART, PART_CUT, PART_OUTSIDE).map { Size(images[it]) } to listOf(PART, PART_FILLS, PART_CONTAINED, PART_CUT).map { Drawn(images[it]) }
		}
		val (part, cut, outside) = sizes
		val (shown, fills, contained, cutShown) = drawn
		assertDp(10, 20, part)
		assertEquals("the part is the red end of the flag's red and the blue next to it", listOf(Color.RED, Color.BLUE), shown.at(2 to 10, 7 to 10))
		assertEquals("the part is stretched to the square", listOf(Color.RED, Color.BLUE, Color.RED), fills.at(10 to 20, 30 to 20, 10 to 38))
		assertEquals(
			"the part is at its own size in the middle of the square",
			listOf(CLEAR, Color.RED, Color.BLUE, CLEAR),
			contained.at(2 to 10, 7 to 10, 12 to 10, 17 to 10),
		)
		assertDp(10, 10, cut)
		assertEquals("the part that reaches past the flag is cut to its blue corner", listOf(Color.BLUE, Color.BLUE), cutShown.at(2 to 2, 8 to 8))
		assertDp(0, 0, outside)
	}

	@Test
	fun anImageThatCoversItsElementIsDrawnPastItUnlessItsElementHidesWhatOverflowsIt() {
		val (past, cut) = read { images -> listOf(COVERS, COVERS_CUT).map { drawnAround(images[it], 4) } }
		// The element is in 4 dp of room, and the flag, twice its size, reaches 20 dp past each side of it.
		assertEquals("the flag is drawn over the room", listOf(Color.RED, Color.BLUE), past.at(1 to 24, 24 to 24))
		assertEquals("the screen shows in the room", listOf(Color.WHITE, Color.BLUE), cut.at(1 to 24, 24 to 24))
	}

	@Test
	fun imagesThatAClickGivesAnotherImageShowItAtItsSizeAndNoneWhenTheyAreGivenNone() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::loaded) { true }

			tap(image(scenario, CLICKED_IN_A_SQUARE))

			texts(scenario, { loaded(it) && Size(images(it)[CLICKED]).isDp(20, 40) }) { true }
			assertEquals(Color.GREEN, onActivity(scenario) { Drawn(images(it)[CLICKED]).at(10, 20) })
			assertEquals(
				"the square shows the image as high as it is, in its middle",
				listOf(Color.GREEN, CLEAR),
				onActivity(scenario) { Drawn(images(it)[CLICKED_IN_A_SQUARE]).at(20 to 2, 5 to 20) },
			)

			tap(image(scenario, CLICKED_IN_A_SQUARE))

			texts(scenario, { laidOut(it) && Size(images(it)[CLICKED]).isDp(0, 0) }) { true }
			val shown = onActivity(scenario) { activity ->
				val square = images(activity)[CLICKED_IN_A_SQUARE].view!!
				val parent = square.parent as ViewGroup
				val index = parent.indexOfChild(square)
				parent.removeView(square)
				parent.addView(square, index)
				Drawn(square).at(20 to 2, 5 to 20)
			}
			assertEquals("the square shows no image, also once it left its window and came back", listOf(CLEAR, CLEAR), shown)
			texts(scenario, ::laidOut) { true }

			tap(image(scenario, CLICKED_IN_A_SQUARE))

			texts(scenario, { loaded(it) && Size(images(it)[CLICKED]).isDp(40, 20) }) { true }
			assertEquals(Color.RED, onActivity(scenario) { Drawn(images(it)[CLICKED]).at(5, 10) })
			assertEquals(
				"the square shows the flag as wide as it is, in its middle",
				listOf(CLEAR, Color.RED),
				onActivity(scenario) { Drawn(images(it)[CLICKED_IN_A_SQUARE]).at(20 to 2, 5 to 20) },
			)
		}
	}

	@Test
	fun anImageThatAFingerGoesDownOnIsShownAnotherWayAndThenAsItWas() {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			val before = presses(texts(scenario, ::loaded) { true })

			tap(image(scenario, PRESSED))

			texts(scenario) { presses(it) == before + 1 }
			val blue = onActivity(scenario) { Drawn(images(it)[PRESSED]).at(5, 2) }
			assertTrue("the flag covers its element in gray, and draws ${Integer.toHexString(blue)}", isGray(blue))

			tap(image(scenario, PRESSED))

			texts(scenario) { presses(it) == before + 2 }
			val contained = onActivity(scenario) { Drawn(images(it)[PRESSED]).at(5 to 2, 5 to 20) }
			assertEquals("the flag is in the middle of its element in color", listOf(CLEAR, Color.RED), contained)
		}
	}

	@Test
	fun theRowsOfAListAreAsHighAsTheImagesInThem() {
		val (first, second, between) = read { images ->
			val tops = listOf(FIRST_ROW, SECOND_ROW).map { index -> Rect().also { images[index].globalVisibleRect(it) }.top }
			Triple(Size(images[FIRST_ROW]), Size(images[SECOND_ROW]), tops[1] - tops[0])
		}
		assertDp(40, 20, first)
		assertDp(40, 20, second)
		assertTrue("the second row is $between pixels under the first", Size(0, between, first.density).isDp(0, 28))
	}

	@Test
	fun animatedImagesPlayOverAndOverInAnImageAndInAText() = whileAnimated { scenario ->
		val views = listOf<(GpuiActivity) -> View>({ images(it)[GIF].view!! }, { images(it)[WEBP].view!! }, { images(it)[FRAMES].view!! }, ::pressed)
		for (view in views) {
			for (color in listOf(Color.RED, Color.BLUE, Color.RED, Color.BLUE)) awaitShown(scenario, color, 20, 10, view = view)
		}
	}

	@Test
	fun anAnimatedImageThatFillsLettersPlaysOverAndOverInThem() = whileAnimated { scenario ->
		val (x, y) = onActivity(scenario) { inPaintedLetters(pressed(it)) }
		for (color in listOf(Color.RED, Color.BLUE, Color.RED, Color.BLUE)) awaitShown(scenario, color, x, y, view = ::pressed)
	}

	@Test
	fun animatedImagesPlayOnlyWhileTheyAreInSight() = whileAnimated { scenario ->
		scenario.onActivity { scroll(it).scrollTo(0, (100 * it.resources.displayMetrics.density).toInt()) }
		awaitPlaying(0, "scrolled out of sight")

		scenario.onActivity { scroll(it).scrollTo(0, 0) }
		awaitPlaying(ANIMATED, "scrolled back")

		whileStopped { awaitPlaying(0, "in an activity that is stopped") }
		awaitPlaying(ANIMATED, "in an activity that is started again")

		val gif = onActivity(scenario) { images(it)[GIF].view!! }
		val parent = onActivity(scenario) { (gif.parent as ViewGroup).also { parent -> parent.removeView(gif) } }
		awaitPlaying(ANIMATED - 1, "once one is out of the window")
		scenario.onActivity { parent.addView(gif) }
		awaitPlaying(ANIMATED, "once it is back")
		assertEquals("an image that comes back is not loaded again", ANIMATED, Loads.animated.size)
	}

	@Test
	fun animatedImagesStandStillWhileAnimatorsAreOff() = whileAnimated { scenario ->
		animations(scenario, on = false)
		awaitPlaying(0, "with animators off")
		animations(scenario, on = true)
		awaitPlaying(ANIMATED, "with animators on again")
	}

	@Test
	fun anAnimatedImagePlaysOnWhenTheTextAroundItChanges() = whileAnimated { scenario ->
		val before = presses(texts(scenario) { true })

		tap(image(scenario, PRESSED))

		texts(scenario) { presses(it) == before + 1 }
		awaitPlaying(ANIMATED, "after the text changed")
		assertEquals("the image is not loaded again", ANIMATED, Loads.animated.size)
		tap(image(scenario, PRESSED))
		texts(scenario) { presses(it) == before + 2 }
	}

	private fun whileAnimated(test: (ActivityScenario<GpuiActivity>) -> Unit) {
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::loaded) { true }
			withAnimators(scenario) {
				awaitPlaying(ANIMATED, "in sight")
				test(scenario)
			}
		}
	}

	private fun awaitPlaying(count: Int, state: String) = await("$count animated images to play $state") {
		var playing = -1
		InstrumentationRegistry.getInstrumentation().runOnMainSync { playing = Loads.animated.count { it.isRunning } }
		playing == count
	}

	private fun presses(texts: List<Text>): Int = texts.single { it.text.startsWith(":blink:") }.text.removePrefix(":blink: Pressed ").toInt()

	private fun pressed(activity: GpuiActivity): View {
		val parent = images(activity)[GIF].host
		return (0 until parent.childCount).map(parent::getChildAt).single { !isImage(it) }
	}

	// A point of the painted word whose pixel, and those a dp above and below it, are each wholly of a frame's color.
	private fun inPaintedLetters(view: View): Pair<Int, Int> {
		val drawn = Drawn(view)
		val density = view.resources.displayMetrics.density
		val frames = setOf(Color.RED, Color.BLUE)
		val points = (PAINTED_FROM until (view.width / density).toInt()).flatMap { x -> (1 until (view.height / density).toInt() - 1).map { x to it } }
		return points.first { (x, y) -> drawn.at(x to y - 1, x to y, x to y + 1).all { it in frames } }
	}

	private fun whileServed(port: Int, answer: CountDownLatch = CountDownLatch(0), test: () -> Unit) {
		val flag = InstrumentationRegistry.getInstrumentation().targetContext.assets.open("flag.png").use { it.readBytes() }
		ServerSocket(port, 1, InetAddress.getByName("127.0.0.1")).use { server ->
			thread {
				try {
					while (true) {
						server.accept().use { socket ->
							val request = socket.getInputStream().bufferedReader()
							do {
								val line = request.readLine()
								heard += line
							} while (line.isNotEmpty())
							answer.await()
							val head = "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: ${flag.size}\r\nConnection: close\r\n\r\n"
							socket.getOutputStream().apply {
								write(head.toByteArray())
								write(flag)
								flush()
							}
						}
					}
				} catch (_: SocketException) {
					// The test is over and has closed the server.
				}
			}
			test()
		}
	}

	private fun awaitReplaced(scenario: ActivityScenario<GpuiActivity>, width: Int, color: Int) {
		texts(scenario, { laidOut(it) && Size(images(it)[REPLACED]).isDp(width, 20) }) { true }
		awaitShownNode(scenario, color, 5, 10) { images(it)[REPLACED] }
	}

	private fun scroll(activity: GpuiActivity): NestedScrollView =
		generateSequence<ViewParent>(images(activity)[GIF].host) { it.parent }.filterIsInstance<NestedScrollView>().first()

	private fun <T> read(read: (List<GpuiView.FlatInspection>) -> T): T =
		ActivityScenario.launch(GpuiActivity::class.java).use { scenario ->
			texts(scenario, ::loaded) { true }
			onActivity(scenario) { read(images(it)) }
		}

	private fun image(scenario: ActivityScenario<GpuiActivity>, index: Int): Text =
		onActivity(scenario) { activity -> Text("", Rect().also { images(activity)[index].globalVisibleRect(it) }) }

	private fun loaded(activity: GpuiActivity): Boolean = laidOut(activity) && Loads.underWay.get() == 0

	private fun laidOut(activity: GpuiActivity): Boolean =
		images(activity).size == IMAGES && !activity.findViewById<View>(android.R.id.content).isLayoutRequested

	private fun images(activity: GpuiActivity): List<GpuiView.FlatInspection> =
		gpuiView(activity).inspectNodes(GpuiView.FlatInspection.KIND_IMAGE)

	private fun isImage(view: View) = view.accessibilityClassName == ImageView::class.java.name

	private fun isGray(color: Int): Boolean {
		val gray = Color.red(color)
		return Color.alpha(color) == 255 && gray == Color.green(color) && gray == Color.blue(color) && gray in 1..254
	}

	private fun assertDp(width: Int, height: Int, size: Size) {
		assertTrue("an image that is $width by $height dp is ${size.width} by ${size.height} pixels", size.isDp(width, height))
	}

	private companion object {
		// The images of the app, top to bottom and left to right, and then those of its list's rows.
		const val NATURAL = 0
		const val WIDE = 1
		const val LOW = 2
		const val GRAY = 3
		const val MISSING = 4
		const val SERVED = 5
		const val SAVED = 6
		const val FILLS = 7
		const val CONTAINED = 8
		const val COVERS = 9
		const val AS_IT_IS = 10
		const val SCALED_DOWN = 11
		const val NOT_SCALED_UP = 12
		const val CONTAINED_BY_A_LARGER_ELEMENT = 13
		const val CLICKED = 14
		const val CLICKED_IN_A_SQUARE = 15
		const val PRESSED = 16
		const val COVERS_CUT = 17
		const val REPLACED = 18
		const val IN_MEMORY = 19
		const val FIRST_ROW = 20
		const val SECOND_ROW = 21
		const val GIF = 22
		const val WEBP = 23
		const val FRAMES = 24
		const val PART = 25
		const val PART_FILLS = 26
		const val PART_CONTAINED = 27
		const val PART_CUT = 28
		const val PART_OUTSIDE = 29
		const val EMBEDDED = 30
		const val ASKED = 31
		const val IMAGES = 32

		const val ANIMATED = 5

		// Where the painted word starts in the pressed text, past its image and the space after it.
		const val PAINTED_FROM = 44

		const val CLEAR = 0

		const val GREEN = 0xff008000.toInt()

		// A view cannot be drawn to a bitmap, which is how these tests read what it draws, while it
		// shows a bitmap that only the graphics hardware holds.
		@BeforeClass
		@JvmStatic
		fun keepImagesInMemory() {
			SingletonImageLoader.setSafe { context -> ImageLoader.Builder(context).allowHardware(false).eventListener(Loads).build() }
		}

		// The lines of the requests that the servers of the tests are sent.
		val heard: MutableList<String> = CopyOnWriteArrayList()

		@BeforeClass
		@JvmStatic
		fun askWithTheHeaderOfTheOptions() {
			GpuiHost.registerImageRequestInterceptor { request, context ->
				val option = context.options.optString("fixture")
				if (option.isNotEmpty()) request.httpHeaders(context.headers.newBuilder().set("X-Option", option).build())
			}
		}

		@BeforeClass
		@JvmStatic
		fun saveTheFlagAsAFile() {
			val context = InstrumentationRegistry.getInstrumentation().targetContext
			context.assets.open("flag.png").use { flag -> File(context.filesDir, "flag #1.png").outputStream().use { flag.copyTo(it) } }
		}
	}

	private object Loads : EventListener() {
		val underWay = AtomicInteger()
		val animated: MutableList<Animatable> = CopyOnWriteArrayList()

		override fun onStart(request: ImageRequest) {
			underWay.incrementAndGet()
		}

		override fun onCancel(request: ImageRequest) {
			underWay.decrementAndGet()
		}

		override fun onError(request: ImageRequest, result: ErrorResult) {
			underWay.decrementAndGet()
		}

		override fun onSuccess(request: ImageRequest, result: SuccessResult) {
			((result.image as? DrawableImage)?.drawable as? Animatable)?.let(animated::add)
			underWay.decrementAndGet()
		}
	}
}
