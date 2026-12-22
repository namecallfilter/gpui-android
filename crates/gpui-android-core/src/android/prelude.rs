//! The traits by which this engine adds methods to GPUI's elements, contexts, windows and other
//! types, each imported under no name so that a glob import of the module brings their methods into
//! scope and no name with them. It goes beside GPUI's own [`prelude`](crate::prelude):
//!
//! ```
//! use gpui::android::prelude::*;
//! use gpui::prelude::*;
//! use gpui::{Context, Window, div};
//!
//! struct Screen;
//!
//! impl Render for Screen {
//! 	fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
//! 		div()
//! 			.id("screen")
//! 			.safe_area_padding()
//! 			.on_back(|_, _, _| {})
//! 			.child(format!("{:?}", window.layout_direction()))
//! 	}
//! }
//! ```

#[expect(
	deprecated,
	reason = "the deprecated trait stays in scope for the apps that call it"
)]
pub use super::GradientDrawing as _;
pub use super::{
	AccessibleElement as _, AppExt as _, BackHandlingElement as _, BlendedDrawing as _,
	BrushDrawing as _, ClippedDrawing as _, ClippedElement as _, ContextExt as _, DashPhase as _,
	DragHandleElement as _, DrawnElement as _, DrivenElement as _, FocusWithinElement as _,
	FrameElement as _, GestureElement as _, GroupFocusElement as _, HostCommandDrawing as _,
	HostViewElement as _, ImageDrawing as _, ImageElement as _, InteractiveTextExt as _,
	KeyboardAvoidingElement as _, LayeredDrawing as _, ListElement as _, ListStateExt as _,
	MeasuredElement as _, PointerEventElement as _, RippleElement as _, SafeAreaElement as _,
	ScrollHandleExt as _, ScrollSnapElement as _, StrokeTrim as _, StyledExt as _,
	StyledTextExt as _, SvgElement as _, TextDrawing as _, TouchTargetElement as _,
	TransformedDrawing as _, TransitionElement as _, UniformListScrollHandleExt as _,
	WindowExt as _,
};
