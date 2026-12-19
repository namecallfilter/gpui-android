package io.github.namecallfilter.gpui

import android.graphics.drawable.Drawable
import android.view.View
import coil3.Image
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
	private val view: View,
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

	fun attach(cachePolicy: Int = Wire.ImageCachePolicy.MEMORY_AND_DISK) {
		drawable?.let { return animatedImages.add(it, view) }
		if (loading != null) return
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
				},
				onSuccess = { _, result ->
					finished = true
					loading = null
					isSampled = result.isSampled
				},
			)
			.target(onError = { failed() }, onSuccess = { image ->
				val drawable = image.asDrawable(view.resources)
				this.drawable = drawable
				animatedImages.add(drawable, view)
				loaded(image, drawable)
			})
		if (software) request.allowHardware(false)
		if (cachePolicy == Wire.ImageCachePolicy.DISK || cachePolicy == Wire.ImageCachePolicy.NONE) {
			request.memoryCachePolicy(CachePolicy.DISABLED)
		}
		if (cachePolicy == Wire.ImageCachePolicy.MEMORY || cachePolicy == Wire.ImageCachePolicy.NONE) {
			request.diskCachePolicy(CachePolicy.DISABLED)
		}
		val disposable = SingletonImageLoader.get(view.context).enqueue(request.build())
		if (!finished && !disposable.isDisposed) loading = disposable
	}

	fun detach() {
		stopLoading()
		drawable?.let(animatedImages::remove)
	}

	fun stopLoading() {
		loading?.dispose()
		loading = null
	}
}
