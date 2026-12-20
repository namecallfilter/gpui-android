package io.github.namecallfilter.gpui.examples

import android.graphics.Color
import android.graphics.Rect
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import io.github.namecallfilter.gpui.GpuiActivity
import io.github.namecallfilter.gpui.GpuiView

// Uses now() rather than onActivity() because the previously selected gallery set may animate continuously.
internal fun choose(name: String) {
	await("the gallery's row of sets") { now { activity -> elementOrNull(activity, "Baseline colors") != null } }
	val shown = now { activity -> views(activity.findViewById(android.R.id.content)).also { click(activity, name) } }
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (now { shown.all(View::isAttachedToWindow) }) {
		check(SystemClock.uptimeMillis() < deadline) { "choosing $name does not make the set anew" }
		SystemClock.sleep(50)
	}
}

internal fun onScreen(scenario: ActivityScenario<GpuiActivity>, label: String): Text =
	onActivity(scenario) { activity -> Text("", Rect().also { described(activity, label).getGlobalVisibleRect(it) }) }

internal fun onScreen(view: View): Rect {
	val at = IntArray(2).also(view::getLocationOnScreen)
	return Rect(at[0], at[1], at[0] + view.width, at[1] + view.height)
}

internal fun onScreen(node: GpuiView.FlatInspection): Rect {
	val at = IntArray(2).also(node::locationOnScreen)
	return Rect(at[0], at[1], at[0] + node.width, at[1] + node.height)
}

// Checks for a second that `condition` holds, as after a touch that is not to change it.
internal fun holds(scenario: ActivityScenario<GpuiActivity>, what: String, condition: (GpuiActivity) -> Boolean) {
	val deadline = SystemClock.uptimeMillis() + 1_000
	while (SystemClock.uptimeMillis() < deadline) {
		check(onActivity(scenario, condition)) { "not $what" }
		SystemClock.sleep(16)
	}
}

internal fun entered(view: View): Boolean =
	generateSequence(view) { it.parent as? View }.all { it.scaleX == 1f && it.scaleY == 1f && it.alpha == 1f }

internal fun views(view: View): List<View> =
	listOf(view) + if (view is ViewGroup) (0 until view.childCount).flatMap { views(view.getChildAt(it)) } else emptyList()

// Restores system colors on exit because the Rust app state outlives individual test activities.
internal fun inBaseline(
	show: ((ActivityScenario<GpuiActivity>) -> Unit) -> Unit,
	check: (ActivityScenario<GpuiActivity>) -> Unit,
) {
	shell("cmd uimode night no")
	show { scenario ->
		try {
			scenario.onActivity { click(it, "Baseline colors") }
			check(scenario)
		} finally {
			scenario.onActivity { click(it, "System colors") }
		}
	}
}

internal fun awaitDrawn(count: Int, x: Int, y: Int = x): List<Drawn> =
	awaitDrawn(count) { Color.alpha(it.at(x, y)) == 0xff }

internal fun awaitDrawn(count: Int, drawn: (Drawn) -> Boolean): List<Drawn> {
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val shown = now { activity ->
			canvases(activity).takeIf { it.size == count && it.all { canvas -> canvas.isLaidOut } }?.map(::Drawn)
		}
		if (shown != null && shown.all(drawn)) return shown
		check(SystemClock.uptimeMillis() < deadline) { "the gallery does not draw its $count canvases" }
		SystemClock.sleep(50)
	}
}

internal fun awaitItems(labels: List<String>, expected: List<String>, read: (AccessibilityNodeInfo) -> String) {
	val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
	val deadline = SystemClock.uptimeMillis() + 10_000
	while (true) {
		val items = automation.rootInActiveWindow?.let(::items).orEmpty()
		val got = labels.map { label -> items[label]?.let(read) ?: "not read" }
		if (got == expected) return
		check(SystemClock.uptimeMillis() < deadline) { "a service reads ${labels.zip(got)}, not ${labels.zip(expected)}" }
		SystemClock.sleep(50)
	}
}

// Walks ancestors for collectionInfo to match TalkBack, since unimportant wrappers may sit between item and collection.
internal fun place(item: AccessibilityNodeInfo): String {
	val place = item.collectionItemInfo
	val group = generateSequence(item.parent) { it.parent }.firstNotNullOfOrNull { it.collectionInfo }
	return place(place?.rowIndex, place?.columnIndex, place?.isSelected, group?.rowCount, group?.columnCount)
}

internal fun place(row: Int?, column: Int?, selected: Boolean?, rows: Int?, columns: Int?): String =
	"row $row, column $column, selected $selected, of $rows by $columns"

private fun items(root: AccessibilityNodeInfo): Map<String, AccessibilityNodeInfo> =
	nodes(root)
		.filter { it.collectionItemInfo != null }
		.mapNotNull { item -> nodes(item).firstNotNullOfOrNull { it.text ?: it.contentDescription }?.let { "$it" to item } }
		.distinctBy { it.first }
		.toMap()

private fun nodes(node: AccessibilityNodeInfo): List<AccessibilityNodeInfo> =
	listOf(node) + (0 until node.childCount).flatMap { index -> node.getChild(index)?.let(::nodes).orEmpty() }
