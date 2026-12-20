package io.github.namecallfilter.gpui

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import androidx.annotation.RequiresPermission
import org.json.JSONObject

internal class Notifications(private val context: Context) {
	private val manager = context.getSystemService(NotificationManager::class.java)

	fun registerMethods() {
		GpuiHost.registerBuiltInMethod("gpui.create_notification_channel") { createChannel(it) }
		GpuiHost.registerBuiltInMethod("gpui.delete_notification_channel") { manager.deleteNotificationChannel(it.getString("id")) }
		GpuiHost.registerBuiltInMethod("gpui.post_notification") { post(it) }
		GpuiHost.registerBuiltInMethod("gpui.cancel_notification") { manager.cancel(it.getInt("id")) }
	}

	private fun createChannel(arguments: JSONObject) {
		val importance = when (val name = arguments.getString("importance")) {
			"min" -> NotificationManager.IMPORTANCE_MIN
			"low" -> NotificationManager.IMPORTANCE_LOW
			"default" -> NotificationManager.IMPORTANCE_DEFAULT
			"high" -> NotificationManager.IMPORTANCE_HIGH
			else -> throw IllegalArgumentException("no importance is $name")
		}
		val channel = NotificationChannel(arguments.getString("id"), arguments.getString("name"), importance)
		channel.description = arguments.opt("description") as? String
		manager.createNotificationChannel(channel)
	}

	// Without the annotation, lint fails every app that depends on the host and does not declare the permission.
	@RequiresPermission(Manifest.permission.POST_NOTIFICATIONS)
	private fun post(arguments: JSONObject): String {
		val id = arguments.getString("channel")
		// Android silently drops notifications when the app or channel is disabled, so check explicitly.
		val channel = checkNotNull(manager.getNotificationChannel(id)) { "the app has created no notification channel `$id`" }
		if (!manager.areNotificationsEnabled() || channel.importance == NotificationManager.IMPORTANCE_NONE) return "blocked"
		val text = arguments.getString("text")
		val notification = Notification.Builder(context, id)
			.setSmallIcon(icon())
			.setContentTitle(arguments.getString("title"))
			.setContentText(text)
			.setStyle(Notification.BigTextStyle().bigText(text))
			.setContentIntent(opensApp(arguments.opt("link") as? String))
			.setAutoCancel(true)
		val notificationId = arguments.getInt("id")
		GpuiHost.customizeNotification(notification, notificationId, id)
		manager.notify(notificationId, notification.build())
		return "posted"
	}

	private fun icon(): Int {
		val application = context.packageManager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
		val icon = application.metaData?.getInt(ICON) ?: 0
		check(icon != 0) { "the manifest gives its application no `$ICON` meta-data with the icon of its notifications" }
		return icon
	}

	private fun opensApp(link: String?): PendingIntent {
		val launcher = checkNotNull(context.packageManager.getLaunchIntentForPackage(context.packageName)?.component) {
			"the app has no Activity that the launcher starts"
		}
		val intent = if (link == null) {
			Intent.makeMainActivity(launcher)
		} else {
			// Deliver the deep link to the existing activity instance instead of stacking a new one.
			Intent(Intent.ACTION_VIEW, Uri.parse(link)).setComponent(launcher)
				.addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
		}
		// PendingIntents match on all but extras, so without FLAG_UPDATE_CURRENT a tap would carry those of an equal one that the
		// app made earlier.
		val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
		return PendingIntent.getActivity(context, 0, intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), flags)
	}

	private companion object {
		const val ICON = "io.github.namecallfilter.gpui.notification_icon"
	}
}
