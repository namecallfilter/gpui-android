package io.github.namecallfilter.gpui

import android.app.Activity
import android.app.Fragment
import android.content.Intent
import android.content.IntentSender
import android.os.Bundle
import androidx.activity.result.ActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.StartIntentSenderForResult
import androidx.core.content.IntentCompat
import java.util.UUID
import kotlinx.coroutines.CompletableDeferred

// Platform Fragment survives Activity recreation on any Activity subclass (no ComponentActivity requirement).
@Suppress("DEPRECATION")
internal class ResultFragment : Fragment() {
	override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) = complete(ActivityResult(resultCode, data))

	// Answers as ComponentActivity does; interrupted permission dialogs deliver empty arrays.
	override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
		val data = Intent()
			.putExtra(RequestMultiplePermissions.EXTRA_PERMISSIONS, permissions)
			.putExtra(RequestMultiplePermissions.EXTRA_PERMISSION_GRANT_RESULTS, grantResults)
		complete(ActivityResult(Activity.RESULT_OK, data))
	}

	override fun onDestroy() {
		super.onDestroy()
		if (activity.isFinishing) takeWaiting()?.completeExceptionally(NoActivityException())
	}

	// ComponentActivity's ActivityResultRegistry starts these two actions other than as an Activity, and so does this.
	private fun start(intent: Intent) {
		when (intent.action) {
			RequestMultiplePermissions.ACTION_REQUEST_PERMISSIONS ->
				requestPermissions(intent.getStringArrayExtra(RequestMultiplePermissions.EXTRA_PERMISSIONS)!!, 0)
			StartIntentSenderForResult.ACTION_INTENT_SENDER_REQUEST -> {
				val extra = StartIntentSenderForResult.EXTRA_INTENT_SENDER_REQUEST
				val request = IntentCompat.getParcelableExtra(intent, extra, IntentSenderRequest::class.java)!!
				try {
					startIntentSenderForResult(request.intentSender, 0, request.fillInIntent, request.flagsMask, request.flagsValues, 0, null)
				} catch (e: IntentSender.SendIntentException) {
					val data = Intent(intent.action).putExtra(StartIntentSenderForResult.EXTRA_SEND_INTENT_EXCEPTION, e)
					complete(ActivityResult(Activity.RESULT_CANCELED, data))
				}
			}
			else -> startActivityForResult(intent, 0)
		}
	}

	private fun complete(result: ActivityResult) {
		takeWaiting()?.complete(result)
		remove()
	}

	private fun takeWaiting() = waiting.remove(arguments.getString(REQUEST))

	private fun remove() {
		fragmentManager.beginTransaction().remove(this).commitAllowingStateLoss()
	}

	companion object {
		private const val REQUEST = "request"

		// Keyed by process-unique UUID so restored fragments from a killed process never collide; main thread only.
		private val waiting = HashMap<String, CompletableDeferred<ActivityResult>>()

		suspend fun <I, O> await(contract: ActivityResultContract<I, O>, input: I): O {
			GpuiHost.withActivity { contract.getSynchronousResult(it, input) }?.let { return it.value }
			val request = UUID.randomUUID().toString()
			val result = CompletableDeferred<ActivityResult>()
			waiting[request] = result
			try {
				GpuiHost.withActivity { activity ->
					val fragment = ResultFragment()
					fragment.arguments = Bundle().apply { putString(REQUEST, request) }
					activity.fragmentManager.beginTransaction().add(fragment, null).commitNowAllowingStateLoss()
					try {
						fragment.start(contract.createIntent(activity, input))
					} catch (e: Exception) {
						fragment.remove()
						throw e
					}
				}
				val answer = result.await()
				return contract.parseResult(answer.resultCode, answer.data)
			} finally {
				waiting.remove(request)
			}
		}
	}
}
