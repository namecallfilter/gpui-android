package io.github.namecallfilter.gpui

import android.view.View

/**
 * Has the app told of what a layout moves as it starts to move and once it is at rest, and not in each frame between, as
 * an animation of a size or the keyboard lays [view] out in every frame.
 */
internal class AtRest(private val view: View, private val tell: () -> Unit) : Runnable {
	private var watching = false
	private var moved = false
	private var untold = false

	/** Returns whether to tell the app of a move now. If not, [tell] is called once no frame moves anything. */
	fun tellsOfMove(): Boolean {
		moved = true
		if (watching) {
			untold = true
			return false
		}
		watching = true
		view.postOnAnimation(this)
		return true
	}

	override fun run() {
		if (moved) {
			moved = false
			view.postOnAnimation(this)
			return
		}
		watching = false
		if (untold) {
			untold = false
			tell()
		}
	}
}
