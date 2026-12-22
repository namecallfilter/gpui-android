package io.github.namecallfilter.gpui

import kotlin.math.min

internal class ListTarget {
	// Kept until the target row's real node is laid out (placeholders have estimated heights).
	private var asked: Asked? = null

	// Kept from the batch that asks for a smooth scroll until the list is laid out and starts it.
	var glide: Asked? = null
		private set

	var atStart = true

	// Whether the list follows its end: its ListFollowsEnd prop is set and it was at its end when it was last laid out. An
	// ask from the app stops it following until the list is laid out again: the app asks a list that follows its end only
	// to scroll there, which takes it there all the same.
	var following = false

	val asking: Boolean get() = asked != null

	fun splice(start: Int, removed: Int, inserted: Int) {
		asked = asked?.after(start, removed, inserted)
		glide = glide?.after(start, removed, inserted)
	}

	fun moveRow(from: Int, to: Int) {
		asked = asked?.afterMove(from, to)
		glide = glide?.afterMove(from, to)
	}

	fun scrollTo(row: Int, offset: Int) {
		asked = Row(row, offset)
		glide = null
		following = false
	}

	fun reveal(row: Int, at: Int) {
		asked = Reveal(row, at, moving = false)
		glide = null
		following = false
	}

	// Moves where the list was asked to scroll to `by` px toward its end, unless it was asked for no place among its rows.
	// A glide that has yet to start is where it would have ended.
	fun jump(by: Int, count: Int): Boolean {
		glide?.let { asked = it }
		glide = null
		val row = (asked as? Row)?.takeIf { it.row < count } ?: return false
		asked = row.copy(offset = row.offset + by)
		return true
	}

	fun glideTo(place: Asked) {
		asked = null
		glide = place
		following = false
	}

	fun startGlide(): Asked? = glide.also { glide = null }

	fun move(at: Int) {
		asked = (asked as? Reveal)?.copy(at = at, moving = true)
	}

	fun scrollToStart() {
		asked = null
		glide = null
		atStart = true
		following = false
	}

	fun scrolled() {
		asked = null
	}

	fun laidOut(count: Int, hasNode: (Int) -> Boolean) {
		val row = min(asked?.row ?: return, count - 1)
		if (row < 0 || hasNode(row)) asked = null
	}

	// A list whose rows do not fill it is at its start and its end at once, and one that follows its end keeps that in
	// sight as rows come to fill it.
	fun next(count: Int): Place? = when (val asked = asked) {
		is Row -> if (asked.row < count) asked else End
		is Reveal -> asked.copy(row = min(asked.row, count - 1)).takeIf { count > 0 }
		null -> null
	} ?: Start.takeIf { atStart && !following }

	sealed interface Place

	sealed interface Asked : Place {
		val row: Int

		// Must match ScrollTop::after in crates/gpui-android-core/src/elements/list.rs.
		fun after(start: Int, removed: Int, inserted: Int): Asked {
			if (row < start) return this
			val gone = row - start < removed
			val row = if (gone) start else row - removed + inserted
			return when (this) {
				is Row -> Row(row, if (gone) 0 else offset)
				is Reveal -> copy(row = row)
			}
		}

		fun afterMove(from: Int, to: Int): Asked = after(from, 1, 0).after(to, 0, 1)
	}

	data class Row(override val row: Int, val offset: Int) : Asked

	data class Reveal(override val row: Int, val at: Int, val moving: Boolean) : Asked

	data object End : Place

	data object Start : Place
}
