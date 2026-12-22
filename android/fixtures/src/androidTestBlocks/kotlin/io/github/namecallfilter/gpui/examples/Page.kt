package io.github.namecallfilter.gpui.examples

import android.graphics.Rect
import android.view.View
import androidx.core.widget.NestedScrollView
import androidx.test.core.app.ActivityScenario
import io.github.namecallfilter.gpui.GpuiActivity

internal fun scrollTo(scenario: ActivityScenario<GpuiActivity>, tag: String) = await("$tag to be laid out") {
	onActivity(scenario) { activity ->
		val view = activity.window.decorView.findViewWithTag<View>(tag)?.takeIf { it.isLaidOut } ?: return@onActivity false
		val page = generateSequence(view.parent) { it.parent }.first { it is NestedScrollView } as NestedScrollView
		page.scrollTo(0, Rect().also { page.offsetDescendantRectToMyCoords(view, it) }.top)
		true
	}
}
