package io.github.namecallfilter.gpui

import kotlin.math.min

internal class ListTarget {
	// Kept until the target row's real node is laid out (placeholders have estimated heights).
	private var asked: Asked? = null

	var atStart = true

	val asking: Boolean get() = asked != null

	// Must match ScrollTop::after in crates/gpui-android-core/src/elements/list.rs.
	fun splice(start: Int, removed: Int, inserted: Int) {
		val asked = asked ?: return
		if (asked.row < start) return
		val gone = asked.row - start < removed
		val row = if (gone) start else asked.row - removed + inserted
		this.asked = when (asked) {
			is Row -> Row(row, if (gone) 0 else asked.offset)
			is Reveal -> asked.copy(row = row)
		}
	}

	fun moveRow(from: Int, to: Int) {
		splice(from, 1, 0)
		splice(to, 0, 1)
	}

	fun scrollTo(row: Int, offset: Int) {
		asked = Row(row, offset)
	}

	fun reveal(row: Int, at: Int) {
		asked = Reveal(row, at, moving = false)
	}

	fun move(at: Int) {
		asked = (asked as? Reveal)?.copy(at = at, moving = true)
	}

	fun scrollToStart() {
		asked = null
		atStart = true
	}

	fun scrolled() {
		asked = null
	}

	fun laidOut(count: Int, hasNode: (Int) -> Boolean) {
		val row = min(asked?.row ?: return, count - 1)
		if (row < 0 || hasNode(row)) asked = null
	}

	fun next(count: Int): Place? = when (val asked = asked) {
		is Row -> if (asked.row < count) asked else End
		is Reveal -> asked.copy(row = min(asked.row, count - 1)).takeIf { count > 0 }
		null -> null
	} ?: Start.takeIf { atStart }

	sealed interface Place

	sealed interface Asked : Place {
		val row: Int
	}

	data class Row(override val row: Int, val offset: Int) : Asked

	data class Reveal(override val row: Int, val at: Int, val moving: Boolean) : Asked

	data object End : Place

	data object Start : Place
}
