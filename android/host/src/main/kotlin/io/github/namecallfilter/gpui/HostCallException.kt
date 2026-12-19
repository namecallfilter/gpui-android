package io.github.namecallfilter.gpui

import org.json.JSONObject

/**
 * Fails a method or a stream registered with [GpuiHost] for a reason that Rust can match: Rust gets
 * `HostError::Coded` with [code], [message], and the JSON of [details]. Any other exception that a
 * method or a stream throws reaches Rust as `HostError::Failed`, with its stack trace logged.
 */
open class HostCallException(
	val code: String,
	override val message: String,
	val details: JSONObject? = null,
) : Exception(message)
