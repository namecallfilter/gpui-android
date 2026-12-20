// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingToolbar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/AppBar.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/FloatingToolbarTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/DockedToolbarTokens.kt`.
//
// Copyright 2024 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Material's docked and floating toolbars.

mod docked;
mod floating;

pub use docked::FlexibleBottomAppBar;
pub use floating::{FloatingToolbar, FloatingToolbarExitDirection};
use gpui::{AnyElement, Hsla};

use crate::{BarAction, ColorScheme};

#[derive(Clone, Copy)]
struct Colors {
	container: Hsla,
	content: Hsla,
	fab_container: Hsla,
	fab_content: Hsla,
}

impl Colors {
	fn of(scheme: &ColorScheme, vibrant: bool) -> Self {
		if vibrant {
			Self {
				container: scheme.primary_container.into(),
				content: scheme.on_primary_container.into(),
				fab_container: scheme.tertiary_container.into(),
				fab_content: scheme.on_tertiary_container.into(),
			}
		} else {
			Self {
				container: scheme.surface_container.into(),
				content: scheme.on_surface.into(),
				fab_container: scheme.primary_container.into(),
				fab_content: scheme.on_primary_container.into(),
			}
		}
	}

	/// `items`, with this toolbar's content color for the standard and outlined icon buttons and
	/// the custom ones.
	fn items(self, items: impl IntoIterator<Item = BarAction>) -> impl Iterator<Item = AnyElement> {
		items
			.into_iter()
			.map(move |item| item.colored(self.content))
	}
}
