package io.github.namecallfilter.gpui

import android.content.Context
import android.graphics.drawable.Drawable
import android.os.Handler
import android.os.Looper
import android.view.View
import coil3.Image
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.asDrawable
import coil3.request.CachePolicy
import coil3.request.Disposable
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.size.Scale
import coil3.size.Size

internal class LoadedImage(
	private var view: View,
	private val animatedImages: AnimatedImages,
	private val uri: String,
	private val size: Size,
	private val scale: Scale = Scale.FIT,
	// A drawable is drawn into a Bitmap's software Canvas only if it holds no hardware bitmap.
	private val software: Boolean = false,
	private val failed: () -> Unit = {},
	private val loaded: (Image, Drawable) -> Unit,
) {
	var drawable: Drawable? = null
		private set

	var isSampled = true
		private set

	private var loading: Disposable? = null
	private var pendingStart: ((ImageLoader) -> Unit)? = null
	private var waitingForLoader = false

	fun attach(cachePolicy: Int = Wire.ImageCachePolicy.MEMORY_AND_DISK) {
		drawable?.let { return animatedImages.add(it, view) }
		if (loading != null || pendingStart != null) return
		var finished = false
		val request = ImageRequest.Builder(view.context)
			.data(uri)
			.fetcherFactory(InMemoryImages)
			.size(size)
			.scale(scale)
			.precision(Precision.INEXACT)
			.listener(
				onError = { _, _ ->
					finished = true
					loading = null
					failed()
				},
				onSuccess = { _, result ->
					finished = true
					loading = null
					isSampled = result.isSampled
					val drawable = result.image.asDrawable(view.resources)
					this.drawable = drawable
					animatedImages.add(drawable, view)
					loaded(result.image, drawable)
				},
			)
		if (software) request.allowHardware(false)
		if (cachePolicy == Wire.ImageCachePolicy.DISK || cachePolicy == Wire.ImageCachePolicy.NONE) {
			request.memoryCachePolicy(CachePolicy.DISABLED)
		}
		if (cachePolicy == Wire.ImageCachePolicy.MEMORY || cachePolicy == Wire.ImageCachePolicy.NONE) {
			request.diskCachePolicy(CachePolicy.DISABLED)
		}
		val built = request.build()
		val start: (ImageLoader) -> Unit = { loader ->
			val disposable = loader.enqueue(built)
			if (!finished && !disposable.isDisposed) loading = disposable
		}
		if (ImageLoaderInit.ready) {
			start(SingletonImageLoader.get(view.context))
		} else {
			pendingStart = start
			if (!waitingForLoader) {
				waitingForLoader = true
				ImageLoaderInit.enqueue(view.context, this)
			}
		}
	}

	internal fun enqueueWith(loader: ImageLoader) {
		waitingForLoader = false
		val start = pendingStart ?: return
		pendingStart = null
		start(loader)
	}

	internal fun clearPending() {
		waitingForLoader = false
		pendingStart = null
	}

	fun rebindView(next: View) {
		if (view === next) return
		view = next
		drawable?.let { animatedImages.add(it, next) }
	}

	fun detach() {
		stopLoading()
		drawable?.let(animatedImages::remove)
	}

	fun stopLoading() {
		pendingStart = null
		loading?.dispose()
		loading = null
	}
}

// Moves first-time Coil ServiceLoader/OkHttp/decoder initialization off the main thread so it never
// stalls the first frame; once initialized, subsequent loads enqueue directly on the main thread.
private object ImageLoaderInit {
	private val mainThread = Handler.createAsync(Looper.getMainLooper())
	private val waiting = ArrayList<LoadedImage>()
	private var starting = false

	@Volatile
	var ready = false
		private set

	fun enqueue(context: Context, image: LoadedImage) {
		waiting.add(image)
		if (starting) return
		starting = true
		val app = context.applicationContext
		Thread({
			try {
				val loader = SingletonImageLoader.get(app)
				ready = true
				mainThread.post {
					val pending = waiting.toTypedArray()
					waiting.clear()
					starting = false
					for (item in pending) item.enqueueWith(loader)
				}
			} catch (error: Throwable) {
				mainThread.post {
					val pending = waiting.toTypedArray()
					waiting.clear()
					starting = false
					for (item in pending) item.clearPending()
					throw error
				}
			}
		}, "gpui-image-init").apply {
			isDaemon = true
			start()
		}
	}
}
