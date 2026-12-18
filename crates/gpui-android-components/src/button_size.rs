// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ToggleButton.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonXSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonSmallTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonMediumTokens.kt`, `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonLargeTokens.kt` and `compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/tokens/ButtonXLargeTokens.kt`.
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

//! The sizes of Material's buttons.

/// The size of a [`Button`](crate::Button), a [`ToggleButton`](crate::ToggleButton) or an
/// [`IconButton`](crate::IconButton): one of Material's five, from extra small to extra large. A
/// [`SplitButton`](crate::SplitButton) is the size of its leading button.
///
/// Each size is a container height, with the padding, icon, type style and corners that go with
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonSize {
	/// 32 dp tall.
	ExtraSmall,
	/// 40 dp tall, the size of a button that the app gives no other.
	#[default]
	Small,
	/// 56 dp tall.
	Medium,
	/// 96 dp tall.
	Large,
	/// 136 dp tall.
	ExtraLarge,
}

impl ButtonSize {
	pub(crate) fn container_height(self) -> f32 {
		match self {
			Self::ExtraSmall => 32.,
			Self::Small => 40.,
			Self::Medium => 56.,
			Self::Large => 96.,
			Self::ExtraLarge => 136.,
		}
	}
}
