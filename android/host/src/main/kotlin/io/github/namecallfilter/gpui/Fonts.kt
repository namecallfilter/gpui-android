package io.github.namecallfilter.gpui

import android.content.res.AssetManager
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontFamily
import android.graphics.fonts.FontStyle
import android.util.Log
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.roundToInt

// App-bundled/added families override system families of the same name, and a registered typeface overrides both until
// fonts of its family are added.
//
// The app's thread adds fonts and measures text in them while the main thread draws text. The lock is held only to look
// into the maps and never while a font is read or a typeface is built, so that neither thread waits for that.
internal object Fonts {
	private val lock = Any()
	private val families = HashMap<String, Family>()
	private val registered = HashMap<String, Typeface>()

	// What `resolve` built of each family, by the key of its style.
	private val typefaces = HashMap<String, HashMap<Int, Typeface>>()
	private val variedTypefaces = object : LinkedHashMap<Pair<Typeface, String>, Typeface>(16, 0.75f, true) {
		override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Pair<Typeface, String>, Typeface>) =
			size > VARIED_TYPEFACES
	}
	private var assetsRead = false

	@Volatile
	var version = 0
		private set

	// Main thread only.
	fun readAssets(assets: AssetManager) {
		if (assetsRead) return
		assetsRead = true
		val compressed = mutableListOf<String>()
		for (path in fontFiles(assets, ASSETS)) {
			if (!stored(assets, path)) compressed += "assets/$path"
			val faces = try {
				StreamFontBytes { assets.open(path) }.use {
					fontFaces(it) { warning -> Log.w(TAG, "assets/$path: $warning") }
				}
			} catch (e: UnreadableFont) {
				Log.w(TAG, "assets/$path is not a font that the host can read: ${e.message}")
				continue
			} catch (e: IOException) {
				Log.w(TAG, "assets/$path could not be read", e)
				continue
			}
			synchronized(lock) {
				faces.forEachIndexed { index, face ->
					add(Source("assets/$path", face) { drawable(Font.Builder(assets, path).setTtcIndex(index)) })
				}
			}
		}
		if (compressed.isNotEmpty()) {
			Log.w(
				TAG,
				"${compressed.joinToString()}: the APK holds these fonts compressed, so each is inflated to read its names " +
					"and again to draw it. Store fonts uncompressed: androidResources { noCompress += listOf(\"ttf\", " +
					"\"otf\", \"ttc\") }",
			)
		}
	}

	fun build(files: Array<ByteArray>): List<Pair<FontFace, Font>> = files.withIndex().flatMap { (index, bytes) ->
		val buffer = ByteBuffer.allocateDirect(bytes.size).apply {
			put(bytes)
			flip()
		}
		try {
			fontFaces(fontBytes(buffer)) { Log.w(TAG, "font $index: $it") }
				.mapIndexed { ttc, face -> face to drawable(Font.Builder(buffer).setTtcIndex(ttc)) }
		} catch (e: UnreadableFont) {
			throw UnreadableFont("font $index: ${e.message}")
		} catch (e: IOException) {
			throw UnreadableFont("font $index: ${e.message}")
		} catch (e: IllegalArgumentException) {
			// Android throws IllegalArgumentException when a font has a valid name table but fails Font/FontFamily validation.
			throw UnreadableFont("font $index: ${e.message}")
		}
	}

	fun read(file: File): List<Pair<FontFace, Font>> = try {
		StreamFontBytes { file.inputStream() }
			.use { fontFaces(it) { warning -> Log.w(TAG, "$file: $warning") } }
			.mapIndexed { ttc, face -> face to drawable(Font.Builder(file).setTtcIndex(ttc)) }
	} catch (e: UnreadableFont) {
		throw IllegalArgumentException("$file is not a font that the host can read: ${e.message}", e)
	} catch (e: IOException) {
		throw IllegalArgumentException("$file could not be read as a font", e)
	}

	fun add(fonts: List<Pair<FontFace, Font>>) {
		if (fonts.isEmpty()) return
		synchronized(lock) {
			for ((face, font) in fonts) {
				add(Source("an added font", face) { font })
				registered.remove(face.family)
				changed(face.family)
			}
		}
	}

	private fun add(source: Source) {
		val family = source.face.family
		families[family] = Family(families[family]?.sources.orEmpty() + source)
	}

	fun register(family: String, typeface: Typeface) = synchronized(lock) {
		registered[family] = typeface
		changed(family)
	}

	private fun changed(family: String) {
		typefaces.remove(family)
		variedTypefaces.clear()
		version++
	}

	fun resolve(family: String, weight: Float, italic: Boolean): Typeface {
		val style = FontStyle(
			weight.toInt().coerceIn(1, 1000),
			if (italic) FontStyle.FONT_SLANT_ITALIC else FontStyle.FONT_SLANT_UPRIGHT,
		)
		val key = key(style.weight, style.slant)
		val from: Int
		val base: Typeface?
		val fonts: Family?
		synchronized(lock) {
			typefaces[family]?.get(key)?.let { return it }
			from = version
			base = registered[family]
			fonts = if (base == null) families[family] else null
		}
		val built = fonts?.typeface(style)
			?: Typeface.create(base ?: Typeface.create(family, Typeface.NORMAL), style.weight, italic)
		// Another thread can have built it too, or have given the family other fonts since.
		return synchronized(lock) {
			if (version == from) typefaces.getOrPut(family) { HashMap(4) }.getOrPut(key) { built } else built
		}
	}

	// Only Paint derives a typeface at other values of its axes, and a Paint ignores settings equal to its last.
	fun varied(typeface: Typeface, settings: String): Typeface {
		val key = typeface to settings
		synchronized(lock) { variedTypefaces[key] }?.let { return it }
		val varied = Paint().apply {
			this.typeface = typeface
			fontVariationSettings = settings
		}.typeface
		return synchronized(lock) { variedTypefaces.getOrPut(key) { varied } }
	}

	// A font of a family, which is read once a text is drawn in the family.
	private class Source(name: String, val face: FontFace, load: () -> Font) {
		// Null if it could not be read.
		val font: Font? by lazy(LazyThreadSafetyMode.PUBLICATION) {
			try {
				load()
			} catch (e: IOException) {
				Log.w(TAG, "$name could not be read as a font", e)
				null
			} catch (e: IllegalArgumentException) {
				Log.w(TAG, "$name could not be read as a font", e)
				null
			}
		}
	}

	private class Family(val sources: List<Source>) {
		private val drawn by lazy(LazyThreadSafetyMode.PUBLICATION) {
			ofDrawnWidth(sources.mapNotNull { source -> source.font?.let { it to source.face } }) { it.second.width }
				.distinctBy { (font) -> key(font.style.weight, font.style.slant) }
		}

		// Null if none of the family's fonts could be read.
		fun typeface(style: FontStyle): Typeface? {
			val faces = faces(style) ?: return null
			return Typeface.CustomFallbackBuilder(faces)
				.setStyle(style)
				.setSystemFallback(DEFAULT_FAMILY)
				.build()
		}

		private fun faces(style: FontStyle): FontFamily? {
			val (font, face) = drawn.minByOrNull { (font) -> distance(font.style, style) } ?: return null
			// Wrap a variable `wght` face alone so its resolved weight cannot collide with another font's style in the family.
			face.weights?.let { return FontFamily.Builder(atWeight(font, it, style.weight)).build() }
			return drawn.drop(1).fold(FontFamily.Builder(drawn[0].first)) { builder, (font) -> builder.addFont(font) }.build()
		}
	}

	// Matches minikin's computeMatch (Android 10-16).
	private fun distance(font: FontStyle, style: FontStyle) =
		abs(font.weight / 100 - style.weight / 100) + if (font.slant == style.slant) 0 else 2

	// Set weight to the clamped axis value so Android still synthesizes faux-bold past the axis maximum.
	private fun atWeight(font: Font, weights: ClosedFloatingPointRange<Float>, weight: Int): Font {
		val at = weight.toFloat().coerceIn(weights)
		return Font.Builder(font.buffer)
			.setTtcIndex(font.ttcIndex)
			.setFontVariationSettings("'wght' $at")
			.setWeight(at.roundToInt())
			.build()
	}

	// Build a single-font FontFamily to eagerly detect fonts missing a `cmap` table, which Font.Builder alone accepts.
	private fun drawable(builder: Font.Builder): Font = builder.build().also { FontFamily.Builder(it).build() }

	private const val ASSETS = "fonts"

	private const val DEFAULT_FAMILY = "sans-serif"

	private const val VARIED_TYPEFACES = 64

	private const val TAG = "gpui"

	private val EXTENSIONS = setOf("ttf", "otf", "ttc")

	private fun key(weight: Int, slant: Int) = weight * 2 + slant

	// Only uncompressed APK assets can be opened via openFd.
	private fun stored(assets: AssetManager, path: String): Boolean = try {
		assets.openFd(path).close()
		true
	} catch (e: IOException) {
		false
	}

	private fun fontFiles(assets: AssetManager, directory: String): List<String> =
		assets.list(directory).orEmpty().sorted().flatMap { name ->
			val path = "$directory/$name"
			if (name.substringAfterLast('.').lowercase() in EXTENSIONS) listOf(path) else fontFiles(assets, path)
		}
}

// Matches CSS Fonts 3 § 5.2 / font-kit normal-width selection: 5 if present, else widest < 5, else narrowest > 5.
internal fun <T> ofDrawnWidth(fonts: List<T>, width: (T) -> Int): List<T> {
	val widths = fonts.map(width)
	val drawn = if (NORMAL_WIDTH in widths) NORMAL_WIDTH else widths.filter { it < NORMAL_WIDTH }.maxOrNull() ?: widths.minOrNull()
	return fonts.filter { width(it) == drawn }
}
