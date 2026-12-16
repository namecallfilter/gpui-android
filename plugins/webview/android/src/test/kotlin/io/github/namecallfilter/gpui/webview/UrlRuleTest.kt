package io.github.namecallfilter.gpui.webview

import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Test

class UrlRuleTest {
	@Test
	fun anEndpointIsItsUrlWithAnyQueryOrFragment() {
		assertEquals(
			listOf(CALLBACK, "$CALLBACK?code=1", "$CALLBACK#token=1", "$CALLBACK?code=1#token=1"),
			matches(
				"""{"endpoint":"$CALLBACK"}""",
				CALLBACK,
				"$CALLBACK?code=1",
				"$CALLBACK#token=1",
				"$CALLBACK?code=1#token=1",
				"$CALLBACK-help",
				"$CALLBACK/more",
				"https://other.test/?next=$CALLBACK",
			),
		)
	}

	@Test
	fun aPrefixIsWhatTheWholeUrlStartsWith() {
		assertEquals(
			listOf("https://app.test/", "https://app.test/a?b#c"),
			matches(
				"""{"prefix":"https://app.test/"}""",
				"https://app.test/",
				"https://app.test/a?b#c",
				"https://app.test.evil.test/",
				"https://app.test@evil.test/",
			),
		)
	}

	@Test
	fun whatAUrlContainsCanBeInItsFragment() {
		assertEquals(
			listOf("https://any.test/page#access_token=1"),
			matches("""{"contains":"#access_token="}""", "https://any.test/page#access_token=1", "https://any.test/page?access_token=1"),
		)
	}

	private fun matches(rule: String, vararg urls: String): List<String> {
		val (parsed) = UrlRule.list(JSONArray("[$rule]"))
		return urls.filter(parsed::matches)
	}

	private companion object {
		const val CALLBACK = "https://app.test/callback"
	}
}
