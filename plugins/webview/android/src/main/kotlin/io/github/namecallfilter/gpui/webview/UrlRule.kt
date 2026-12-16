package io.github.namecallfilter.gpui.webview

import org.json.JSONArray

/** The Rust crate's `UrlRule`. */
internal class UrlRule(private val kind: String, private val text: String) {
	fun matches(url: String): Boolean = when (kind) {
		"endpoint" -> url.startsWith(text) && (url.length == text.length || url[text.length] in "?#")
		"prefix" -> url.startsWith(text)
		"contains" -> text in url
		else -> error("no URL rule is called $kind")
	}

	companion object {
		fun list(rules: JSONArray): List<UrlRule> = List(rules.length()) {
			val rule = rules.getJSONObject(it)
			val kind = rule.keys().next()
			UrlRule(kind, rule.getString(kind))
		}
	}
}
