package io.github.namecallfilter.gpui

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

// Matches storage.rs.
internal class Storage(private val context: Context) {
	// Serialized on one thread so reads observe prior writes in call order.
	private val disk = Dispatchers.IO.limitedParallelism(1)

	private val preferences by lazy { context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE) }

	private val secrets by lazy { File(context.noBackupFilesDir, SECRETS) }

	fun registerMethods() {
		GpuiHost.registerBuiltInMethod("gpui.app_dirs") {
			withContext(disk) {
				mapOf(
					"files" to context.filesDir.path,
					"cache" to context.cacheDir.path,
					"no_backup" to context.noBackupFilesDir.path,
					"external_files" to context.getExternalFilesDir(null)?.path,
					"external_cache" to context.externalCacheDir?.path,
				)
			}
		}
		GpuiHost.registerBuiltInMethod("gpui.read_preference") {
			val key = it.getString("key")
			withContext(disk) { preferences.getString(key, null) }
		}
		GpuiHost.registerBuiltInMethod("gpui.write_preference") {
			val key = it.getString("key")
			val value = it.text("value")
			withContext(disk) {
				val editor = preferences.edit()
				if (value == null) editor.remove(key) else editor.putString(key, value)
				check(editor.commit()) { "the preferences could not be written" }
			}
		}
		GpuiHost.registerBuiltInMethod("gpui.read_secret") {
			val key = it.getString("key")
			withContext(disk) { readSecret(key) }
		}
		GpuiHost.registerBuiltInMethod("gpui.write_secret") {
			val key = it.getString("key")
			val value = it.text("value")
			withContext(disk) { writeSecret(key, value) }
		}
	}

	private fun readSecret(key: String): String? {
		val sealed = try {
			secretFile(key).readFully()
		} catch (_: FileNotFoundException) {
			return null
		}
		val cipher = Cipher.getInstance(TRANSFORMATION)
		cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(TAG_BITS, sealed, 0, IV_BYTES))
		cipher.updateAAD(key.toByteArray())
		return String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
	}

	private fun writeSecret(key: String, value: String?) {
		val file = secretFile(key)
		if (value == null) return file.delete()
		val cipher = Cipher.getInstance(TRANSFORMATION)
		cipher.init(Cipher.ENCRYPT_MODE, secretKey())
		cipher.updateAAD(key.toByteArray())
		val sealed = cipher.iv + cipher.doFinal(value.toByteArray())
		secrets.mkdirs()
		val out = file.startWrite()
		try {
			out.write(sealed)
			file.finishWrite(out)
		} catch (e: Exception) {
			file.failWrite(out)
			throw e
		}
	}

	// Hash keys so arbitrary key strings map to valid filenames.
	private fun secretFile(key: String): AtomicFile {
		val hash = MessageDigest.getInstance("SHA-256").digest(key.toByteArray())
		return AtomicFile(File(secrets, hash.joinToString("") { "%02x".format(it) }))
	}

	private fun secretKey(): SecretKey {
		val keys = KeyStore.getInstance(KEYSTORE).apply { load(null) }
		(keys.getKey(KEY_ALIAS, null) as SecretKey?)?.let { return it }
		val spec = KeyGenParameterSpec.Builder(KEY_ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
			.setBlockModes(KeyProperties.BLOCK_MODE_GCM)
			.setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
			.setKeySize(256)
			.build()
		return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).apply { init(spec) }.generateKey()
	}

	private fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)

	companion object {
		const val PREFERENCES = "io.github.namecallfilter.gpui.preferences"
		const val SECRETS = "io.github.namecallfilter.gpui.secrets"
		const val KEY_ALIAS = "io.github.namecallfilter.gpui.secrets"

		private const val KEYSTORE = "AndroidKeyStore"
		private const val TRANSFORMATION = "AES/GCM/NoPadding"
		private const val IV_BYTES = 12
		private const val TAG_BITS = 128
	}
}
