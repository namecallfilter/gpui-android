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

// Main thread only. App-bundled/added families override system families of the same name, and a registered
// typeface overrides both until fonts of its family are added.
internal object Fonts {
	private val families = HashMap<String, Family>()
	private val registered = HashMap<String, Typeface>()
	private val systemBases = HashMap<String, Typeface>()
	private val systemTypefaces = HashMap<String, HashMap<Int, Typeface>>()
	private val variedTypefaces = object : LinkedHashMap<Pair<Typeface, String>, Typeface>(16, 0.75f, true) {
		override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Pair<Typeface, String>, Typeface>) =
			size > VARIED_TYPEFACES
	}
	private var assetsRead = false
	var version = 0
		private set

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
			faces.forEachIndexed { index, face ->
				families.getOrPut(face.family, ::Family).add("assets/$path", face) {
					drawable(Font.Builder(assets, path).setTtcIndex(index))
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
		for ((face, font) in fonts) {
			families.getOrPut(face.family, ::Family).add("an added font", face) { font }
			registered.remove(face.family)
			systemTypefaces.remove(face.family)
		}
		if (fonts.isEmpty()) return
		variedTypefaces.clear()
		version++
	}

	fun register(family: String, typeface: Typeface) {
		registered[family] = typeface
		systemTypefaces.remove(family)
		variedTypefaces.clear()
		version++
	}

	fun resolve(family: String, weight: Float, italic: Boolean): Typeface {
		val fontWeight = weight.toInt().coerceIn(1, 1000)
		if (family !in registered) typeface(family, fontWeight, italic)?.let { return it }
		val styleKey = key(fontWeight, if (italic) FontStyle.FONT_SLANT_ITALIC else FontStyle.FONT_SLANT_UPRIGHT)
		val cached = systemTypefaces[family]
		cached?.get(styleKey)?.let { return it }
		val base = registered[family] ?: systemBases.getOrPut(family) { Typeface.create(family, Typeface.NORMAL) }
		val built = Typeface.create(base, fontWeight, italic)
		(cached ?: HashMap<Int, Typeface>(4).also { systemTypefaces[family] = it })[styleKey] = built
		return built
	}

	// Only Paint derives a typeface at other values of its axes, and a Paint ignores settings equal to its last.
	fun varied(typeface: Typeface, settings: String): Typeface = variedTypefaces.getOrPut(typeface to settings) {
		Paint().apply {
			this.typeface = typeface
			fontVariationSettings = settings
		}.typeface
	}

	fun typeface(family: String, weight: Int, italic: Boolean): Typeface? {
		val fonts = families[family] ?: return null
		val style = FontStyle(weight, if (italic) FontStyle.FONT_SLANT_ITALIC else FontStyle.FONT_SLANT_UPRIGHT)
		val key = key(style.weight, style.slant)
		fonts.typefaces[key]?.let { return it }
		val faces = fonts.faces(style) ?: run {
			families.remove(family)
			return null
		}
		return Typeface.CustomFallbackBuilder(faces)
			.setStyle(style)
			.setSystemFallback(DEFAULT_FAMILY)
			.build()
			.also { fonts.typefaces[key] = it }
	}

	private class Family {
		private val waiting = mutableListOf<Triple<String, FontFace, () -> Font>>()
		private val built = mutableListOf<Pair<Font, FontFace>>()
		private var drawn: List<Pair<Font, FontFace>>? = null
		val typefaces = HashMap<Int, Typeface>()

		fun add(source: String, face: FontFace, load: () -> Font) {
			waiting += Triple(source, face, load)
			drawn = null
			typefaces.clear()
		}

		fun faces(style: FontStyle): FontFamily? {
			val drawn = this.drawn ?: build().also { this.drawn = it }
			val (font, face) = drawn.minByOrNull { (font) -> distance(font.style, style) } ?: return null
			// Wrap a variable `wght` face alone so its resolved weight cannot collide with another font's style in the family.
			face.weights?.let { return FontFamily.Builder(atWeight(font, it, style.weight)).build() }
			return drawn.drop(1).fold(FontFamily.Builder(drawn[0].first)) { builder, (font) -> builder.addFont(font) }.build()
		}

		private fun build(): List<Pair<Font, FontFace>> {
			for ((source, face, load) in waiting) {
				try {
					built += load() to face
				} catch (e: IOException) {
					Log.w(TAG, "$source could not be read as a font", e)
				} catch (e: IllegalArgumentException) {
					Log.w(TAG, "$source could not be read as a font", e)
				}
			}
			waiting.clear()
			return ofDrawnWidth(built) { it.second.width }
				.distinctBy { (font) -> key(font.style.weight, font.style.slant) }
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
