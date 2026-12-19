package io.github.namecallfilter.gpui

import android.app.Activity
import android.os.CancellationSignal
import androidx.credentials.CreateCredentialResponse
import androidx.credentials.CreatePublicKeyCredentialRequest
import androidx.credentials.CreatePublicKeyCredentialResponse
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.GetPublicKeyCredentialOption
import androidx.credentials.PublicKeyCredential
import androidx.credentials.exceptions.CreateCredentialCancellationException
import androidx.credentials.exceptions.CreateCredentialException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.NoCredentialException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import org.json.JSONObject

internal object Passkeys {
	fun registerMethods() {
		GpuiHost.registerBuiltInMethod("gpui.create_passkey") { arguments ->
			val request = CreatePublicKeyCredentialRequest(arguments.getString("request_json"))
			try {
				val response = ask<CreateCredentialResponse, CreateCredentialException> { activity, signal, callback ->
					CredentialManager.create(activity).createCredentialAsync(activity, request, signal, activity.mainExecutor, callback)
				}
				(response as CreatePublicKeyCredentialResponse).registrationResponseJson
			} catch (e: CreateCredentialCancellationException) {
				null
			}
		}
		GpuiHost.registerBuiltInMethod("gpui.get_passkey") { arguments ->
			val request = GetCredentialRequest(listOf(GetPublicKeyCredentialOption(arguments.getString("request_json"))))
			try {
				val response = ask<GetCredentialResponse, GetCredentialException> { activity, signal, callback ->
					CredentialManager.create(activity).getCredentialAsync(activity, request, signal, activity.mainExecutor, callback)
				}
				val credential = response.credential as PublicKeyCredential
				JSONObject().put("outcome", "signed").put("response_json", credential.authenticationResponseJson)
			} catch (e: GetCredentialCancellationException) {
				JSONObject().put("outcome", "cancelled")
			} catch (e: NoCredentialException) {
				JSONObject().put("outcome", "no_passkey")
			}
		}
	}

	// Await outside withActivity so Activity recreation does not cancel the in-flight CredentialManager flow.
	private suspend fun <R, E : Exception> ask(start: (Activity, CancellationSignal, CredentialManagerCallback<R, E>) -> Unit): R {
		val done = CompletableDeferred<R>()
		val signal = CancellationSignal()
		val callback = object : CredentialManagerCallback<R, E> {
			override fun onResult(result: R) {
				done.complete(result)
			}

			override fun onError(e: E) {
				done.completeExceptionally(e)
			}
		}
		GpuiHost.withActivity { start(it, signal, callback) }
		try {
			return done.await()
		} catch (e: CancellationException) {
			signal.cancel()
			throw e
		}
	}
}
