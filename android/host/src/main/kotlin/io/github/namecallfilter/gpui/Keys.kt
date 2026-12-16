package io.github.namecallfilter.gpui

import android.view.KeyEvent
import android.view.inputmethod.InputMethodManager

// Offers hardware keys to Rust asynchronously: claims them immediately during dispatch, then
// re-dispatches unhandled keys back to Android in order via InputMethodManager.
internal class Keys(private val host: GpuiView) {
	private class Offered(val id: Int, val event: KeyEvent, var used: Boolean?)

	private val offered = ArrayDeque<Offered>()
	private val givenBack = ArrayList<KeyEvent>()
	private val used = HashSet<Int>()
	private val captured = HashSet<Int>()

	fun offer(event: KeyEvent): Boolean {
		// Skip re-dispatched keys and IME soft keys (which interleave with text edits).
		if (event in givenBack || event.flags and KeyEvent.FLAG_SOFT_KEYBOARD != 0) return false
		val code = event.keyCode
		val plain = event.getUnicodeChar(event.metaState and PLAIN)
		when (event.action) {
			KeyEvent.ACTION_DOWN -> {
				val waits = offered.isNotEmpty() || givenBack.isNotEmpty()
				val id = Bridge.nativeKeyDown(host.attachmentId, code, event.metaState, plain, event.unicodeChar, event.repeatCount > 0, waits)
				if (id == NOT_OFFERED) {
					used.remove(code)
					return false
				}
				offered.add(Offered(id, event, null))
			}
			KeyEvent.ACTION_UP -> {
				Bridge.nativeKeyUp(host.attachmentId, code, event.metaState, plain, event.unicodeChar)
				val downWaits = offered.any { it.event.keyCode == code } || givenBack.any { it.keyCode == code }
				if (!downWaits) return used.remove(code)
				offered.add(Offered(NOT_OFFERED, event, false))
				settle()
			}
			else -> return false
		}
		return true
	}

	fun offerUnhandled(event: KeyEvent): Boolean {
		val code = event.keyCode
		if (event.action == KeyEvent.ACTION_UP) return (captured.remove(code) || code in used) && offer(event)
		if (code !in captured && host.rootView.findFocus() != null) return false
		return offer(event).also { if (it) captured.add(code) }
	}

	fun awaits(id: Int) = offered.any { it.id == id }

	fun answered(id: Int, used: Boolean) {
		offered.first { it.id == id }.used = used
		settle()
	}

	fun clear() {
		offered.clear()
		givenBack.clear()
		used.clear()
		captured.clear()
	}

	private fun settle() {
		while (true) {
			val first = offered.firstOrNull() ?: return
			val isUsed = first.used ?: return
			val code = first.event.keyCode
			// Do not re-dispatch a key that arrived via offerUnhandled; Android would route it right back there.
			if (!isUsed && code in captured) return
			offered.removeFirst()
			val isKept = when {
				first.event.action == KeyEvent.ACTION_UP -> used.remove(code)
				isUsed -> used.add(code).let { true }
				else -> used.remove(code).let { false }
			}
			if (!isKept) giveBack(first.event)
		}
	}

	private fun giveBack(event: KeyEvent) {
		// Clear FLAG_FROM_SYSTEM so Android does not clone the event and break identity matching in givenBack.
		val again = KeyEvent.changeFlags(event, event.flags and KeyEvent.FLAG_FROM_SYSTEM.inv())
		givenBack.add(again)
		// Posts back to the window's view hierarchy and fallback handling (e.g. focus navigation).
		host.context.getSystemService(InputMethodManager::class.java).dispatchKeyEventFromInputMethod(host, again)
		host.post { givenBack.remove(again) }
	}

	private companion object {
		const val NOT_OFFERED = 0
		const val PLAIN = KeyEvent.META_SHIFT_MASK or KeyEvent.META_NUM_LOCK_ON
	}
}
