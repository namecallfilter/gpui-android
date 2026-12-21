package io.github.namecallfilter.gpui

import android.view.InputDevice
import android.view.MotionEvent

// Android only hovers the innermost clickable view; track full ancestor chains to match GPUI hover semantics.
internal class Hover(private val host: Host) {
	interface Host {
		fun nodesUnder(x: Float, y: Float, reports: (node: Int) -> Boolean): List<Int>

		fun show(node: Int, hovered: Boolean)

		fun report(node: Int, hovered: Boolean)

		fun move(x: Float, y: Float)
	}

	private var over = emptyList<Int>()
	private val declared = HashSet<Int>()
	private var told = emptyList<Int>()

	operator fun contains(node: Int) = node in over

	fun declare(node: Int, reports: Boolean) {
		if (reports) {
			declared.add(node)
		} else {
			declared.remove(node)
			if (node in told) told -= node
		}
	}

	fun forget(node: Int) {
		declare(node, false)
		if (node in over) over -= node
	}

	fun clear() {
		over = emptyList()
		declared.clear()
		told = emptyList()
	}

	fun follow(event: MotionEvent) {
		// Ignore TalkBack touch-exploration hover events (SOURCE_TOUCHSCREEN).
		if (!event.isFromSource(InputDevice.SOURCE_MOUSE) && !event.isFromSource(InputDevice.SOURCE_STYLUS)) return
		if (event.actionMasked == MotionEvent.ACTION_HOVER_EXIT) {
			end()
		} else {
			moveTo(host.nodesUnder(event.x, event.y) { it in declared })
			host.move(event.x, event.y)
		}
	}

	fun end() = moveTo(emptyList())

	private fun moveTo(nodes: List<Int>) {
		val left = over - nodes
		val entered = nodes - over
		over = nodes
		for (node in left) host.show(node, false)
		for (node in entered) host.show(node, true)
		for (node in told - nodes) host.report(node, false)
		val reported = nodes.filter { it in declared }
		for (node in reported - told) host.report(node, true)
		told = reported
	}
}
