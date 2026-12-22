package io.github.namecallfilter.gpui

import android.graphics.BlendMode
import android.graphics.Paint
import android.view.View

// Android draws a view with a layer type, and all that is in it, into a texture first, and then draws the texture with
// the layer's paint and the view's opacity.
internal fun showLayer(view: View) {
	val box = view.background as? Box
	val isLayer = box?.isLayer == true || (view is CanvasNodeView && view.shown.drawing.isLayer)
	view.setLayerType(if (isLayer) View.LAYER_TYPE_HARDWARE else View.LAYER_TYPE_NONE, layerPaint(box?.blendMode))
}

internal fun layerPaint(blend: BlendMode?): Paint? = blend?.let { Paint().apply { blendMode = it } }
