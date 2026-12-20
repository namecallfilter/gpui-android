package io.github.namecallfilter.gpui

import android.graphics.PointF
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction
import android.view.accessibility.AccessibilityNodeInfo.RangeInfo
import android.view.accessibility.AccessibilityNodeProvider
import android.widget.Button
import android.widget.CheckBox
import android.widget.ImageView
import android.widget.ProgressBar
import android.widget.RadioButton
import android.widget.SeekBar
import android.widget.Switch
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityEventCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.CollectionInfoCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat.CollectionItemInfoCompat
import kotlin.math.abs

internal class NodeAccessibility(private val gpui: GpuiView) : View.AccessibilityDelegate() {
	var clickable = false
	var label = ""
	var role: Int? = null
	var checked: Int? = null
	var selected: Boolean? = null
	var expanded: Boolean? = null
	var disabled = false
	var range: Wire.ValueRange? = null
	var stateDescription = ""
	var adjustable = false
	var dismissable = false
	var paneTitle = ""
	var selectableGroup = false
	var error: String? = null
	var hidden = false
	var testTag = ""
	var clickLabel = ""
	var longPressLabel = ""
	var customActions = emptyList<String>()
	var roleDescription = ""
	var mergeDescendants = false
	var traversalBefore = ""
	var traversalAfter = ""
	var collection: Wire.CollectionInfo? = null
	var collectionItem: Wire.CollectionItemInfo? = null

	val isEmpty: Boolean
		get() = !describes && !clickable && !adjustable && !dismissable && paneTitle.isEmpty() && !hidden &&
			!selectableGroup && selected == null && !extra

	val isUsed: Boolean
		get() = !isEmpty || testTag.isNotEmpty() || clickLabel.isNotEmpty() || longPressLabel.isNotEmpty() ||
			traversalBefore.isNotEmpty() || traversalAfter.isNotEmpty()

	private val describes: Boolean
		get() = label.isNotEmpty() || role != null || toggled != null || expanded != null || disabled || range != null ||
			stateDescription.isNotEmpty() || error != null || roleDescription.isNotEmpty()

	// What a service is told of the node beside a description: the actions it offers and how it groups what is in it.
	private val extra: Boolean
		get() = customActions.isNotEmpty() || mergeDescendants || collection != null || collectionItem != null

	// Match Compose: non-tab selectable items expose checkable/checked instead of selected.
	private val toggled: Int?
		get() = selected?.takeIf { role != Wire.Role.TAB }?.let { if (it) Wire.Toggled.TRUE else Wire.Toggled.FALSE } ?: checked

	// Default Compose state descriptions when no explicit stateDescription is set.
	val ownState: Int?
		get() {
			val selected = selected
			return when {
				stateDescription.isNotEmpty() -> null
				selected != null && role != Wire.Role.TAB -> if (selected) R.string.gpui_selected else R.string.gpui_not_selected
				checked == Wire.Toggled.MIXED -> R.string.gpui_partially_checked
				role == Wire.Role.SWITCH && checked == Wire.Toggled.TRUE -> R.string.gpui_on
				role == Wire.Role.SWITCH && checked == Wire.Toggled.FALSE -> R.string.gpui_off
				role == Wire.Role.PROGRESS_INDICATOR && range == null -> R.string.gpui_in_progress
				else -> null
			}
		}

	fun applyTo(view: View, changeType: Int) {
		// TextInputView labels are populated via nameInput() rather than contentDescription.
		val description = label.ifEmpty { null }?.takeIf { view !is TextInputView }
		val relabelled = view.contentDescription?.toString() != description
		if (relabelled) view.contentDescription = description
		view.accessibilityPaneTitle = paneTitle.ifEmpty { null }
		// A list keeps RecyclerView's delegate, which tells this beside what the list tells of itself.
		if (view !is ListView) {
			val own = own(view)
			when {
				isUsed -> view.accessibilityDelegate = this
				own != null -> ViewCompat.setAccessibilityDelegate(view, own)
				else -> view.accessibilityDelegate = null
			}
		}
		// Mark IMPORTANT_FOR_ACCESSIBILITY_YES so API 29-34 doesn't prune views whose semantics live
		// only in a delegate (or pane titles when cleared). RecyclerView marks itself YES.
		view.importantForAccessibility = when {
			hidden -> View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
			view is ListView || describes || paneTitle.isNotEmpty() || selectableGroup || dismissable || extra ->
				View.IMPORTANT_FOR_ACCESSIBILITY_YES
			else -> View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
		}
		// Prevent screen readers from skipping past non-clickable semantic containers into child text. A list's
		// rows stay stops of their own unless it merges them.
		view.isScreenReaderFocusable = (mergeDescendants || describes && view !is ListView) && !hidden
		if (!relabelled) notifyAccessibilityChange(view, changeType, gpui.accessibilityManager)
	}

	override fun getAccessibilityNodeProvider(host: View): AccessibilityNodeProvider? =
		(host as? ChildrenView)?.flatAccessibilityProvider() ?: super.getAccessibilityNodeProvider(host)

	override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
		val own = own(host)
		if (own == null) super.onInitializeAccessibilityNodeInfo(host, info)
		else own.onInitializeAccessibilityNodeInfo(host, AccessibilityNodeInfoCompat.wrap(info))
		tell(host, info)
	}

	// Adds what the node tells to the info that its view's own delegate gave.
	fun tell(host: View, info: AccessibilityNodeInfo) {
		touchBox(host)?.let { widen(host, info, it) }
		if (testTag.isNotEmpty()) info.viewIdResourceName = testTag
		when (role) {
			Wire.Role.BUTTON -> info.className = Button::class.java.name
			Wire.Role.CHECKBOX -> info.className = CheckBox::class.java.name
			Wire.Role.SWITCH -> info.className = Switch::class.java.name
			Wire.Role.RADIO_BUTTON -> info.className = RadioButton::class.java.name
			Wire.Role.SLIDER -> info.className = SeekBar::class.java.name
			Wire.Role.PROGRESS_INDICATOR -> info.className = ProgressBar::class.java.name
			Wire.Role.IMAGE -> info.className = ImageView::class.java.name
			Wire.Role.HEADING -> info.isHeading = true
			Wire.Role.TAB -> AccessibilityNodeInfoCompat.wrap(info).roleDescription = gpui.resources.getString(R.string.gpui_tab)
		}
		if (roleDescription.isNotEmpty()) AccessibilityNodeInfoCompat.wrap(info).roleDescription = roleDescription
		traversed(traversalBefore)?.let(info::setTraversalBefore)
		traversed(traversalAfter)?.let(info::setTraversalAfter)
		toggled?.let { checked ->
			info.isCheckable = true
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				info.checked = when (checked) {
					Wire.Toggled.TRUE -> AccessibilityNodeInfo.CHECKED_STATE_TRUE
					Wire.Toggled.MIXED -> AccessibilityNodeInfo.CHECKED_STATE_PARTIAL
					else -> AccessibilityNodeInfo.CHECKED_STATE_FALSE
				}
			} else {
				@Suppress("DEPRECATION") // Its replacement, which can be in part, came in API 36.
				info.isChecked = checked == Wire.Toggled.TRUE
			}
		}
		if (role == Wire.Role.TAB && selected == true) info.isSelected = true
		// Match Compose: an already-selected tab or radio button does not expose ACTION_CLICK.
		if ((role == Wire.Role.TAB || role == Wire.Role.RADIO_BUTTON) && selected == true) {
			info.isClickable = false
			info.removeAction(AccessibilityAction.ACTION_CLICK)
		}
		labelAction(info, AccessibilityAction.ACTION_CLICK, clickLabel)
		labelAction(info, AccessibilityAction.ACTION_LONG_CLICK, longPressLabel)
		(host.parent as? RowView)?.takeIf { (host as? NodeView)?.node == it.rowNode }?.offerMoves(info)
		if (selectableGroup) tellGroup(host, info)
		collection?.let {
			AccessibilityNodeInfoCompat.wrap(info).setCollectionInfo(
				CollectionInfoCompat.obtain(it.rows, it.columns, false, CollectionInfoCompat.SELECTION_MODE_NONE),
			)
		}
		selected?.let { tellItem(host, info, it) }
		collectionItem?.let {
			AccessibilityNodeInfoCompat.wrap(info).setCollectionItemInfo(
				CollectionItemInfoCompat.obtain(it.row, it.rowSpan, it.column, it.columnSpan, it.heading, selected == true),
			)
		}
		customActions.forEachIndexed { index, label -> info.addAction(AccessibilityAction(CUSTOM_ACTION_IDS[index], label)) }
		expanded?.let { expanded ->
			if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
				info.expandedState =
					if (expanded) AccessibilityNodeInfo.EXPANDED_STATE_FULL else AccessibilityNodeInfo.EXPANDED_STATE_COLLAPSED
			}
			if (clickable) info.addAction(if (expanded) AccessibilityAction.ACTION_COLLAPSE else AccessibilityAction.ACTION_EXPAND)
		}
		if (dismissable) info.addAction(AccessibilityAction.ACTION_DISMISS)
		if (disabled) info.isEnabled = false
		if (host is TextInputView && label.isNotEmpty()) nameInput(host, info)
		error?.let { error ->
			info.isContentInvalid = true
			info.error = error.ifEmpty { gpui.resources.getString(R.string.gpui_invalid_input) }
		}
		// Compat stores stateDescription in extras on API 29 (before platform API 30).
		val state = stateDescription.ifEmpty { ownState?.let(gpui.resources::getString) }
		if (state != null) AccessibilityNodeInfoCompat.wrap(info).stateDescription = state
		range?.let { range ->
			info.rangeInfo = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
				RangeInfo(RangeInfo.RANGE_TYPE_FLOAT, range.min, range.max, range.value)
			} else {
				@Suppress("DEPRECATION") // RangeInfo constructor added in API 30.
				RangeInfo.obtain(RangeInfo.RANGE_TYPE_FLOAT, range.min, range.max, range.value)
			}
			if (adjustable) {
				// Replace scroll forward/backward with SeekBar-style range stepping while keeping directional scrolls.
				info.removeAction(AccessibilityAction.ACTION_SCROLL_FORWARD)
				info.removeAction(AccessibilityAction.ACTION_SCROLL_BACKWARD)
				info.addAction(AccessibilityAction.ACTION_SET_PROGRESS)
				if (range.value < range.max) info.addAction(AccessibilityAction.ACTION_SCROLL_FORWARD)
				if (range.value > range.min) info.addAction(AccessibilityAction.ACTION_SCROLL_BACKWARD)
			}
		}
	}

	override fun performAccessibilityAction(host: View, action: Int, args: Bundle?): Boolean =
		perform(host, action, args) {
			gpui.accessibilityAction {
				own(host)?.performAccessibilityAction(host, action, args) ?: super.performAccessibilityAction(host, action, args)
			}
		}

	// Performs what the node offers itself, or else what its view's own delegate does.
	fun perform(host: View, action: Int, args: Bundle?, otherwise: () -> Boolean): Boolean {
		if ((host.parent as? RowView)?.takeIf { (host as? NodeView)?.node == it.rowNode }?.move(action) == true) return true
		val node = (host as NodeView).node
		val range = range
		if (adjustable && range != null) {
			when (action) {
				AccessibilityAction.ACTION_SET_PROGRESS.id -> {
					val value = args?.getFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, Float.NaN)
					if (value == null || value.isNaN()) return false
					gpui.rangeAction(node, Wire.AccessibilityAction.SET_VALUE, value.coerceIn(range.min, range.max))
					return true
				}
				AccessibilityNodeInfo.ACTION_SCROLL_FORWARD -> {
					if (range.value >= range.max) return false
					gpui.rangeAction(node, Wire.AccessibilityAction.INCREMENT, 0f)
					return true
				}
				AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD -> {
					if (range.value <= range.min) return false
					gpui.rangeAction(node, Wire.AccessibilityAction.DECREMENT, 0f)
					return true
				}
			}
		}
		if (dismissable && action == AccessibilityNodeInfo.ACTION_DISMISS) {
			gpui.dismissAction(node)
			return true
		}
		val custom = CUSTOM_ACTION_IDS.indexOf(action)
		if (custom in customActions.indices) {
			gpui.customAction(node, custom, customActions[custom])
			return true
		}
		val expanded = expanded
		if (clickable && expanded != null) {
			when (action) {
				AccessibilityNodeInfo.ACTION_EXPAND -> return !expanded && gpui.accessibilityAction { host.performClick() }
				AccessibilityNodeInfo.ACTION_COLLAPSE -> return expanded && gpui.accessibilityAction { host.performClick() }
			}
		}
		return otherwise()
	}

	// TalkBack announces programmatic focus changes from TYPE_VIEW_FOCUSED's contentDescription/text
	// rather than the node, so include the label there (omitting text for passwords).
	override fun onInitializeAccessibilityEvent(host: View, event: AccessibilityEvent) {
		val own = own(host)
		if (own == null) super.onInitializeAccessibilityEvent(host, event) else own.onInitializeAccessibilityEvent(host, event)
		if (event.eventType == AccessibilityEvent.TYPE_VIEW_FOCUSED &&
			host is TextInputView &&
			label.isNotEmpty() &&
			host.text.isNotEmpty()
		) {
			event.contentDescription = if (event.isPassword) label else "${host.text}, $label"
		}
	}

	override fun onPopulateAccessibilityEvent(host: View, event: AccessibilityEvent) {
		val told = event.text.size
		val own = own(host)
		if (own == null) super.onPopulateAccessibilityEvent(host, event) else own.onPopulateAccessibilityEvent(host, event)
		if (host !is TextInputView || label.isEmpty() || host.text.isNotEmpty()) return
		event.text.subList(told, event.text.size).clear()
		event.text.add(inputHint(host))
	}

	// Keep info.text strictly equal to the editable text so screen readers can measure/select it.
	// TalkBack reads hintText on empty inputs, tooltipText on non-empty inputs (without triggering a
	// visual tooltip), and contentDescription on password fields.
	private fun nameInput(input: TextInputView, info: AccessibilityNodeInfo) {
		when {
			info.isPassword -> info.contentDescription = label
			input.text.isEmpty() -> {
				info.text = ""
				info.hintText = inputHint(input)
				info.isShowingHintText = false
			}
			else -> info.tooltipText = label
		}
	}

	private fun inputHint(input: TextInputView): String =
		listOfNotNull(label, input.hint?.toString()?.ifEmpty { null }).joinToString(", ")

	private fun labelAction(info: AccessibilityNodeInfo, action: AccessibilityAction, text: String) {
		if (text.isNotEmpty() && action in info.actionList) info.addAction(AccessibilityAction(action.id, text))
	}

	private fun own(view: View): AccessibilityDelegateCompat? = (view as? ScrollYView)?.scrollAccessibility

	private fun traversed(tag: String): View? = tag.ifEmpty { null }?.let { gpui.findViewWithTag(it) }

	private fun tellGroup(host: View, info: AccessibilityNodeInfo) {
		val items = items(host as? ParentView ?: return)
		if (items.isEmpty()) return
		val row = isRow(items)
		val count = items.size
		AccessibilityNodeInfoCompat.wrap(info).setCollectionInfo(
			CollectionInfoCompat.obtain(if (row) 1 else count, if (row) count else 1, false, CollectionInfoCompat.SELECTION_MODE_NONE),
		)
	}

	private fun tellItem(host: View, info: AccessibilityNodeInfo, selected: Boolean) {
		val group = groupOf(host) ?: return
		val items = items(group)
		val index = items.indexOf(host)
		if (index < 0) return
		val row = isRow(items)
		AccessibilityNodeInfoCompat.wrap(info).setCollectionItemInfo(
			CollectionItemInfoCompat.obtain(if (row) 0 else index, 1, if (row) index else 0, 1, false, selected),
		)
	}

	private fun widen(host: View, info: AccessibilityNodeInfo, box: Rect) {
		var parent = host.parent as? View ?: return
		while (parent.letsBoxesOut) parent = parent.parent as? View ?: return
		val inWindow = IntArray(2)
		host.getLocationInWindow(inWindow)
		box.offset(inWindow[0], inWindow[1])
		val shown = Rect()
		if (!parent.getGlobalVisibleRect(shown) || !box.intersect(shown)) return
		if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) info.setBoundsInWindow(box)
		val onScreen = IntArray(2)
		host.getLocationOnScreen(onScreen)
		box.offset(onScreen[0] - inWindow[0], onScreen[1] - inWindow[1])
		info.setBoundsInScreen(box)
	}
}

private fun groupOf(view: View): ParentView? {
	var parent = view.parent
	while (parent is View) {
		if (tells(parent)) return (parent as? ParentView)?.takeIf { it.accessibility?.selectableGroup == true }
		parent = parent.parent
	}
	return null
}

private fun items(group: ParentView): List<View> =
	told(group.content).filter { (it as? InteractiveView)?.accessibility?.selected != null }

private fun told(content: ViewGroup): List<View> =
	(0 until content.childCount).map(content::getChildAt).flatMap { child ->
		if (child is ParentView && !tells(child)) told(child.content) else listOf(child)
	}

private fun tells(view: View): Boolean =
	(view as? InteractiveView)?.accessibility?.isEmpty == false || view is ScrollNode || view is ListView ||
		view.accessibilityLiveRegion != View.ACCESSIBILITY_LIVE_REGION_NONE

private fun isRow(items: List<View>): Boolean {
	var across = 0f
	var down = 0f
	// Compare in window coordinates because items may sit at different depths inside non-semantic wrappers.
	val middles = items.map { item ->
		val inWindow = IntArray(2).also(item::getLocationInWindow)
		PointF(inWindow[0] + item.width / 2f, inWindow[1] + item.height / 2f)
	}
	for ((middle, next) in middles.zipWithNext()) {
		across += abs(next.x - middle.x)
		down += abs(next.y - middle.y)
	}
	return items.size < 2 || down < across
}

// Send directly from the view for live regions, state descriptions, and errors (matching View.setStateDescription)
// so the event preserves this view as its source instead of coalescing at the parent.
internal fun notifyAccessibilityChange(view: View, changeType: Int, accessibility: AccessibilityManager) {
	if (!accessibility.isEnabled) return
	if (view.accessibilityLiveRegion == View.ACCESSIBILITY_LIVE_REGION_NONE &&
		changeType != AccessibilityEventCompat.CONTENT_CHANGE_TYPE_STATE_DESCRIPTION &&
		changeType != ERROR_CHANGE
	) {
		view.parent?.notifySubtreeAccessibilityStateChanged(view, view, changeType)
	} else {
		@Suppress("DEPRECATION") // AccessibilityEvent constructor added in API 30.
		val event = AccessibilityEvent.obtain(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
		event.contentChangeTypes = changeType
		view.sendAccessibilityEventUnchecked(event)
	}
}

// androidx.core keeps these ids for custom actions, as Compose gives its own.
private val CUSTOM_ACTION_IDS = intArrayOf(
	androidx.core.R.id.accessibility_custom_action_0, androidx.core.R.id.accessibility_custom_action_1,
	androidx.core.R.id.accessibility_custom_action_2, androidx.core.R.id.accessibility_custom_action_3,
	androidx.core.R.id.accessibility_custom_action_4, androidx.core.R.id.accessibility_custom_action_5,
	androidx.core.R.id.accessibility_custom_action_6, androidx.core.R.id.accessibility_custom_action_7,
	androidx.core.R.id.accessibility_custom_action_8, androidx.core.R.id.accessibility_custom_action_9,
	androidx.core.R.id.accessibility_custom_action_10, androidx.core.R.id.accessibility_custom_action_11,
	androidx.core.R.id.accessibility_custom_action_12, androidx.core.R.id.accessibility_custom_action_13,
	androidx.core.R.id.accessibility_custom_action_14, androidx.core.R.id.accessibility_custom_action_15,
	androidx.core.R.id.accessibility_custom_action_16, androidx.core.R.id.accessibility_custom_action_17,
	androidx.core.R.id.accessibility_custom_action_18, androidx.core.R.id.accessibility_custom_action_19,
	androidx.core.R.id.accessibility_custom_action_20, androidx.core.R.id.accessibility_custom_action_21,
	androidx.core.R.id.accessibility_custom_action_22, androidx.core.R.id.accessibility_custom_action_23,
	androidx.core.R.id.accessibility_custom_action_24, androidx.core.R.id.accessibility_custom_action_25,
	androidx.core.R.id.accessibility_custom_action_26, androidx.core.R.id.accessibility_custom_action_27,
	androidx.core.R.id.accessibility_custom_action_28, androidx.core.R.id.accessibility_custom_action_29,
	androidx.core.R.id.accessibility_custom_action_30, androidx.core.R.id.accessibility_custom_action_31,
)

internal const val ERROR_CHANGE =
	AccessibilityEventCompat.CONTENT_CHANGE_TYPE_ERROR or AccessibilityEventCompat.CONTENT_CHANGE_TYPE_CONTENT_INVALID
