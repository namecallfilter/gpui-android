package io.github.namecallfilter.gpui

import kotlin.math.max

internal class LayoutLengths(private val attachment: Int) {
	private val tags = IntArray(COUNT) { defaultTagAt(it) }
	private val lengths = FloatArray(COUNT)
	private val laidOutTags = tags.copyOf()
	private val targetTags = tags.copyOf()
	private val laidOutLengths = FloatArray(COUNT)
	private var measuringAuto = 0

	fun tag(prop: Int): Int = tags[index(prop)]

	fun length(prop: Int): Float = lengths[index(prop)]

	fun targetTag(prop: Int): Int = targetTags[index(prop)]

	fun measureIn(prop: Int, tag: Int, target: Float): UnitChange {
		val index = index(prop)
		val change = unitChange(tags[index], lengths[index], tag, target)
		if (change != UnitChange.KEEP) tags[index] = tag
		targetTags[index] = tag
		measured(prop)
		return change
	}

	fun measureAuto(prop: Int) {
		val index = index(prop)
		tags[index] = Wire.LengthTag.DP
		targetTags[index] = Wire.LengthTag.AUTO
		measuringAuto = measuringAuto or (1 shl index)
	}

	fun isMeasuring(prop: Int): Boolean = measuringAuto and (1 shl index(prop)) != 0

	fun measured(prop: Int) {
		measuringAuto = measuringAuto and (1 shl index(prop)).inv()
	}

	fun leaveAuto(prop: Int, size: Float, tag: Int) {
		val index = index(prop)
		tags[index] = Wire.LengthTag.DP
		lengths[index] = size
		targetTags[index] = tag
	}

	fun bindIn(prop: Int, tag: Int) {
		val index = index(prop)
		tags[index] = tag
		targetTags[index] = tag
		measured(prop)
	}

	fun laidOut(prop: Int, tag: Int, length: Float) {
		val index = index(prop)
		laidOutTags[index] = tag
		laidOutLengths[index] = length
	}

	// Clamp non-margin layout lengths >= 0 against spring overshoot.
	fun show(prop: Int, tag: Int, length: Float) {
		val index = index(prop)
		tags[index] = tag
		lengths[index] = if (index in MARGIN until GAP) length else max(length, 0f)
	}

	fun layOut(node: Int, prop: Int): Boolean {
		val index = index(prop)
		val tag = when {
			isMeasuring(prop) -> Wire.LengthTag.AUTO
			// A 0 length adopts targetTag so a 0 fraction in an intrinsic-sized parent does not collapse to auto.
			lengths[index] == 0f && targetTags[index] != Wire.LengthTag.AUTO -> targetTags[index]
			else -> tags[index]
		}
		val length = if (tag == Wire.LengthTag.AUTO) 0f else lengths[index]
		if (laidOutTags[index] == tag && laidOutLengths[index] == length) return false
		laidOutTags[index] = tag
		laidOutLengths[index] = length
		Bridge.nativeShowLayout(attachment, node, prop, tag, length)
		return true
	}

	fun layOutAll(node: Int): Boolean {
		var changed = false
		for (prop in PROPS) changed = layOut(node, prop) or changed
		return changed
	}

	companion object {
		private const val PADDING = 2
		private const val MARGIN = 6
		private const val GAP = 10
		private const val BORDER = 12
		private const val COUNT = 16

		private val PROPS = (Wire.PropId.WIDTH..Wire.PropId.PADDING_LEFT) + (Wire.PropId.MARGIN_TOP..Wire.PropId.ROW_GAP) +
			(Wire.PropId.BORDER_TOP_WIDTH..Wire.PropId.BORDER_LEFT_WIDTH)

		fun has(prop: Int): Boolean =
			prop in Wire.PropId.WIDTH..Wire.PropId.PADDING_LEFT || prop in Wire.PropId.MARGIN_TOP..Wire.PropId.ROW_GAP

		fun defaultTag(prop: Int): Int = defaultTagAt(index(prop))

		fun isDefault(prop: Int, tag: Int, length: Float): Boolean = tag == defaultTag(prop) && length == 0f

		private fun defaultTagAt(index: Int): Int = if (index < PADDING) Wire.LengthTag.AUTO else Wire.LengthTag.DP

		private fun index(prop: Int): Int = when (prop) {
			in Wire.PropId.WIDTH..Wire.PropId.PADDING_LEFT -> prop - Wire.PropId.WIDTH
			in Wire.PropId.MARGIN_TOP..Wire.PropId.ROW_GAP -> prop - Wire.PropId.MARGIN_TOP + MARGIN
			in Wire.PropId.BORDER_TOP_WIDTH..Wire.PropId.BORDER_LEFT_WIDTH -> prop - Wire.PropId.BORDER_TOP_WIDTH + BORDER
			else -> throw IllegalArgumentException("no transition moves the layout prop $prop")
		}
	}
}
