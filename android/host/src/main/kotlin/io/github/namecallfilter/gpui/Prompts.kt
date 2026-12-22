package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.DialogInterface
import android.content.res.Resources
import android.text.method.ScrollingMovementMethod
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlinx.coroutines.CompletableDeferred
import org.json.JSONObject

// Main-thread only.
internal object Prompts {
	private val activities = HashMap<String?, Activity>()
	private val asked = LinkedHashSet<Prompt>()

	fun registerMethods() {
		GpuiHost.registerBuiltInMethod("gpui.show_prompt") { arguments ->
			val prompt = Prompt(arguments)
			asked.add(prompt)
			try {
				prompt.showIn(activities[prompt.window])
				prompt.answer.await()
			} finally {
				asked.remove(prompt)
				prompt.showIn(null)
			}
		}
	}

	// Called as a view starts or stops showing a window, before its Activity is gone, which would leak the dialogs.
	fun shownIn(window: String?, activity: Activity?) {
		if (activity == null) activities.remove(window) else activities[window] = activity
		for (prompt in asked) if (prompt.window == window) prompt.showIn(activity)
	}
}

private class Prompt(private val arguments: JSONObject) {
	val window: String? = arguments.text("window")
	val answer = CompletableDeferred<Int?>()
	private var dialog: AlertDialog? = null

	fun showIn(activity: Activity?) {
		dialog?.dismiss()
		dialog = activity?.let(::show)
	}

	private fun show(activity: Activity): AlertDialog {
		val message = arguments.getString("message")
		val detail = arguments.text("detail")
		val warns = arguments.getBoolean("warns")
		val labels = arguments.getJSONArray("answers").let { answers -> List(answers.length(), answers::getString) }
		val cancel = if (arguments.isNull("cancel")) null else arguments.getInt("cancel")
		// Android shows the icon only beside a title.
		val titled = warns || detail != null
		val text = if (titled) detail else message
		// Android has places for three buttons, and gives a list beneath a message only the room that the message leaves.
		val listed = labels.size > 3
		val builder = AlertDialog.Builder(activity)
			.setTitle(message.takeIf { titled })
			.setMessage(text.takeUnless { listed })
			.setCancelable(cancel != null || labels.isEmpty())
			.setOnCancelListener { answer.complete(cancel) }
		if (warns) builder.setIconAttribute(android.R.attr.alertDialogIcon)
		val dialog = builder.create()
		if (!listed) {
			fun button(which: Int, index: Int) = dialog.setButton(which, labels[index]) { _, _ -> answer.complete(index) }
			val others = labels.indices.filter { it != cancel }
			val places = listOfNotNull(
				DialogInterface.BUTTON_POSITIVE,
				DialogInterface.BUTTON_NEGATIVE.takeIf { cancel == null },
				DialogInterface.BUTTON_NEUTRAL,
			)
			for ((which, index) in places.zip(others)) button(which, index)
			if (cancel != null) button(DialogInterface.BUTTON_NEGATIVE, cancel)
		} else {
			val list = LinearLayout(builder.context).apply { orientation = LinearLayout.VERTICAL }
			if (text != null) list.addView(message(builder.context, text))
			for ((index, label) in labels.withIndex()) {
				val button = Button(builder.context, null, android.R.attr.buttonBarButtonStyle)
				button.text = label
				button.setOnClickListener { answer.complete(index) }
				list.addView(button)
			}
			dialog.setView(ScrollView(builder.context).apply { addView(list) })
		}
		dialog.show()
		// Android cuts a title off after two lines, and gives what is beneath it only the room that it leaves.
		dialog.findViewById<TextView>(Resources.getSystem().getIdentifier("alertTitle", "id", "android"))?.run {
			isSingleLine = false
			ellipsize = null
			maxHeight = resources.displayMetrics.run { minOf(widthPixels, heightPixels) } / 3
			movementMethod = ScrollingMovementMethod()
			isFocusable = false
			isClickable = false
			isLongClickable = false
		}
		return dialog
	}
}

private fun message(context: Context, text: String) = TextView(context).apply {
	this.text = text
	setTextAppearance(android.R.style.TextAppearance_Material_Subhead)
	val attributes = context.obtainStyledAttributes(intArrayOf(android.R.attr.dialogPreferredPadding))
	val padding = attributes.getDimensionPixelSize(0, 0)
	attributes.recycle()
	setPadding(padding, padding, padding, padding)
}

private fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)
