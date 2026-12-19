// Adapted from Compose Material 3 Adaptive 1.4.0-alpha03, `compose/material3/adaptive/adaptive-layout/src/commonMain/kotlin/androidx/compose/material3/adaptive/layout/ListDetailPaneScaffold.kt` and `compose/material3/adaptive/adaptive-layout/src/commonMain/kotlin/androidx/compose/material3/adaptive/layout/PaneScaffoldDirective.kt`.
//
// Copyright 2023 The Android Open Source Project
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

//! A list beside the detail of what is chosen in it, or one of them, as the window has room for.

use std::fmt;

use gpui::android::{BackEvent, BackHandlingElement};
use gpui::prelude::*;
use gpui::{AnyElement, App, Interactivity, StyleRefinement, Window, div, px};

use crate::interactive::MergedElement;
use crate::window_size_class::{SizeClass, WindowSizeClass};

const LIST_WIDTH: f32 = 360.;
const PANE_SPACING: f32 = 24.;

/// A list and the detail of the item chosen in it, side by side in a window of expanded width,
/// and one at a time in a narrower one, as Compose's `ListDetailPaneScaffold` lays them out.
///
/// Side by side, the list pane is 360 dp wide, and the detail pane takes the rest of the width,
/// 24 dp from it, empty while there is no detail. One at a time, the scaffold shows the detail
/// while there is one, and the list otherwise. The list stays mounted, invisible, while the detail
/// covers it, so that it keeps how far it is scrolled, and it takes no touch and holds no focus
/// meanwhile. The scaffold switches as the window is resized, folded or turned, as
/// [`WindowSizeClass`] follows it.
///
/// While it shows the detail alone, the scaffold takes back, and calls
/// [`on_back`](Self::on_back), for the app to show the list again. Each pane is as tall as the
/// scaffold and lays its element out in a column. The scaffold fills its parent, and pads neither
/// pane by the safe area, so it belongs in content that is padded already, such as a
/// [`Scaffold`](crate::Scaffold)'s. The style that the app gives the scaffold is its own.
#[derive(IntoElement)]
#[must_use]
pub struct ListDetailPaneScaffold {
	list: AnyElement,
	detail: Option<AnyElement>,
	on_back: Option<BackHandler>,
	style: StyleRefinement,
	interactivity: Interactivity,
}

type BackHandler = Box<dyn Fn(&BackEvent, &mut Window, &mut App)>;

impl fmt::Debug for ListDetailPaneScaffold {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("ListDetailPaneScaffold")
			.field("detail", &self.detail.is_some())
			.finish_non_exhaustive()
	}
}

impl ListDetailPaneScaffold {
	/// A scaffold that shows `list`, and no detail.
	pub fn new(list: impl IntoElement) -> Self {
		Self {
			list: list.into_any_element(),
			detail: None,
			on_back: None,
			style: StyleRefinement::default(),
			interactivity: Interactivity::default(),
		}
	}

	/// Shows `detail`, of the item chosen in the list.
	pub fn detail(mut self, detail: impl IntoElement) -> Self {
		self.detail = Some(detail.into_any_element());
		self
	}

	/// Called when the user goes back while the scaffold shows the detail alone. The app leaves
	/// out the detail, so that the scaffold shows the list.
	pub fn on_back(
		mut self, handler: impl Fn(&BackEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_back = Some(Box::new(handler));
		self
	}
}

impl Styled for ListDetailPaneScaffold {
	fn style(&mut self) -> &mut StyleRefinement {
		&mut self.style
	}
}

impl InteractiveElement for ListDetailPaneScaffold {
	fn interactivity(&mut self) -> &mut Interactivity {
		&mut self.interactivity
	}
}

impl StatefulInteractiveElement for ListDetailPaneScaffold {}

impl RenderOnce for ListDetailPaneScaffold {
	fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let side_by_side = WindowSizeClass::of(window).width == SizeClass::Expanded;
		let detail_alone = !side_by_side && self.detail.is_some();
		// Both panes are laid out the same way either way, so that the host keeps their views when
		// the window changes size.
		let pane = || div().flex().flex_col().h_full();
		let (list, detail) = if side_by_side {
			(
				pane().w(px(LIST_WIDTH)).flex_none(),
				pane().flex_1().min_w(px(0.)),
			)
		} else {
			(
				pane()
					.absolute()
					.inset_0()
					.when(detail_alone, Styled::invisible),
				pane().absolute().inset_0(),
			)
		};
		let mut scaffold = div()
			.relative()
			.flex()
			.size_full()
			.when(side_by_side, |scaffold| scaffold.gap(px(PANE_SPACING)));
		scaffold.style().refine(&self.style);
		scaffold
			.merged(self.interactivity)
			.when_some(
				self.on_back.filter(|_| detail_alone),
				BackHandlingElement::on_back,
			)
			.child(list.child(self.list))
			.child(detail.children(self.detail))
	}
}
