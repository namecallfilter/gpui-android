package io.github.namecallfilter.gpui.bench.compose

import androidx.activity.compose.ReportDrawn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun Hello(modifier: Modifier) {
	ReportDrawn()
	var hellos by rememberSaveable { mutableIntStateOf(0) }
	val scheme = MaterialTheme.colorScheme
	val typography = MaterialTheme.typography
	BoxWithConstraints(modifier.fillMaxSize().background(scheme.surface).safeDrawingPadding()) {
		// Centers the content while it fits on the screen, which scrolls once it does not.
		Column(
			Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = maxHeight).padding(24.dp),
			verticalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterVertically),
			horizontalAlignment = Alignment.CenterHorizontally,
		) {
			Text("Hello, world!", style = typography.displaySmall, color = scheme.onSurface, textAlign = TextAlign.Center)
			Text(
				"One screen, drawn by gpui-android and by Jetpack Compose.",
				style = typography.bodyLarge,
				color = scheme.onSurfaceVariant,
				textAlign = TextAlign.Center,
			)
			Column(
				Modifier.clip(MaterialTheme.shapes.extraLarge).background(scheme.primaryContainer).padding(24.dp),
				horizontalAlignment = Alignment.CenterHorizontally,
			) {
				Text("Hellos said", style = typography.bodyLarge, color = scheme.onPrimaryContainer)
				Text("$hellos", Modifier.testTag("count"), style = typography.displayLarge, color = scheme.onPrimaryContainer)
			}
			val height = ButtonDefaults.MediumContainerHeight
			Button(
				onClick = { hellos++ },
				modifier = Modifier.heightIn(height),
				shapes = ButtonDefaults.shapesFor(height),
				contentPadding = ButtonDefaults.contentPaddingFor(height),
			) {
				Icon(Symbols.send, contentDescription = null, modifier = Modifier.size(ButtonDefaults.iconSizeFor(height)))
				Spacer(Modifier.size(ButtonDefaults.iconSpacingFor(height)))
				Text("Say hello", style = ButtonDefaults.textStyleFor(height))
			}
		}
	}
}
