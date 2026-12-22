//! Android-specific extensions and host integration beyond GPUI's cross-platform API.
//!
//! - **Host & bridge:** the [`Host`] boundary, [`main`](macro@main), [`HostMethod`]/[`HostStream`]
//!   calls to Kotlin, [`AppMethod`] callbacks from Kotlin, [`NativeView`] embeds, `TestApp`
//!   (with `test-support`) and the [`wire`] of the batches that it gives, and the [`wasm`] ABI of
//!   an app built for `wasm32-unknown-unknown`.
//! - **Elements & styling:** [`text_input`], [`LiveText`], [`overlay`], [`InlineImage`] and
//!   [`ImageLayer`], [`InlineElement`], [`Brush`] and [`TextShadow`] (of highlights), [`ClippedElement`],
//!   [`DrawnElement`], [`StyledExt`] (blur, transforms, scrollbar colors), [`radial_gradient`],
//!   [`AccessibleElement`], [`RippleElement`], [`HostViewElement`] (decorators and render effects
//!   that the app's Kotlin code registers) and [`HostCommandDrawing`] (its canvas commands),
//!   [`TouchTargetElement`], [`FrameElement`] /
//!   [`FrameHandle`], [`MeasuredElement`], and [`SafeAreaElement`] / [`KeyboardAvoidingElement`].
//! - **Motion & gestures:** [`DrivenValue`], [`DrivenElement`], [`driven_canvas`] /
//!   [`driven_canvas2`], [`TransitionElement`], [`Drag`], [`DragHandleElement`], [`Pinch`],
//!   [`GestureElement`] (long press and double tap), [`PointerEventElement`] (every pointer as
//!   Android has it), [`InteractiveTextExt`] (long presses on a
//!   text's ranges), [`ScrollSnapElement`], [`ScrollHandleExt`], [`ListStateExt`] and
//!   [`UniformListScrollHandleExt`] (animated scrolls), and [`BackHandlingElement`].
//! - **Android platform & services:** [`ContextExt`] (Activity lifecycle), [`Environment`],
//!   [`SystemPalette`], [`SystemBarIcons`] and [`SystemBarsStyle`], [`ScreenOrientation`],
//!   [`HapticFeedback`], [`ToastDuration`], [`Intents`] (permissions, pickers, share),
//!   [`ContentFiles`], notifications, [`MediaSession`], [`PictureInPicture`], [`HostCalendar`],
//!   passkeys, storage/preferences/secrets, [`SaveState`]/[`RestoredState`], and [`MemoryTrims`].

mod accessibility;
mod activity;
mod activity_commands;
#[cfg(any(target_os = "android", test))]
mod android_key;
mod app_ext;
mod app_method;
mod attachment;
mod back;
mod blend_mode;
mod brush;
mod brush_stop;
mod clipped_element;
pub(crate) mod connection;
mod content;
mod drag;
mod drag_handle;
mod drawing;
mod drawn_element;
mod driven_canvas;
mod driven_value;
mod engine;
mod environment;
mod focus_within;
mod font_variations;
mod frame_handle;
mod gestures;
mod group_focus;
mod host;
mod host_calendar;
mod host_event;
mod host_request;
mod host_strings;
mod host_view;
mod image_element;
mod image_layer;
mod inline_element;
mod inline_image;
mod intents;
mod interactive_text;
mod keyboard;
mod keyboard_options;
mod keys;
mod list_element;
mod live_text;
mod measured_element;
mod media_session;
mod memory_trims;
mod monospaced;
mod native_view;
mod notifications;
mod overlay;
mod paragraph;
mod passkey;
mod picture_in_picture;
mod pinch;
mod pointer_event;
pub mod prelude;
mod prompt;
mod queue;
mod render_cause;
mod ripple;
#[cfg(target_os = "android")]
mod runtime;
mod saved_state;
mod scroll_handle_ext;
mod scroll_snap;
mod selection;
mod selection_config;
mod storage;
mod styled_ext;
mod svg_element;
mod system_bars;
mod system_method;
mod system_palette;
#[cfg(feature = "test-support")]
mod test_app;
mod text_input;
mod text_metrics;
mod text_shadow;
mod touch_target;
mod trace_section;
mod transition;
pub mod wasm;
mod window_controls;
mod window_ext;

// The clock that turns and timers are timed with. A guest built for `wasm32` has none of its own,
// and times them with its host's, `wasm::Instant`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use std::time::Instant;

pub use accessibility::{
	Accessibility, AccessibleElement, CustomAction, DismissAction, RangeAction,
};
pub(crate) use activity::ActivityState;
pub use activity::ContextExt;
pub(crate) use activity_commands::ActivityCommands;
pub use app_ext::AppExt;
pub(crate) use app_method::AppMethods;
pub use app_method::{AppCallId, AppMethod};
pub(crate) use attachment::Base;
pub use back::{BackEvent, BackHandlingElement};
pub use blend_mode::BlendMode;
#[expect(
	deprecated,
	reason = "the deprecated alias stays exported for the apps that name it"
)]
pub use brush::TextPaint;
pub use brush::{Brush, RadialShape, RadialSize};
pub use brush_stop::BrushStop;
pub use clipped_element::ClippedElement;
pub use connection::{Connection, connect, take_connection};
pub use content::{
	ContentFiles, ContentInfo, ContentMode, KeepContentAccess, KeptContent, QueryContent,
	ReleaseContentAccess,
};
pub(crate) use drag::NodeDrag;
pub use drag::{Drag, DragBound, DragEnded, DragReleased, DragStarted};
pub use drag_handle::DragHandleElement;
pub use drawing::{
	BlendedDrawing, BrushDrawing, ClippedDrawing, ColorFilter, DashPhase, HostCommandDrawing,
	ImageDrawing, Layer, LayeredDrawing, StrokeTrim, TextDrawing, Transform, TransformedDrawing,
	radial_gradient,
};
#[expect(
	deprecated,
	reason = "the deprecated names stay exported for the apps that use them"
)]
pub use drawing::{Gradient, GradientDrawing};
pub(crate) use drawn_element::DrawingAround;
pub use drawn_element::{Content, DrawnElement};
pub(crate) use driven_canvas::DrivenPaint;
pub use driven_canvas::{DrawingStops, IntervalEnd, driven_canvas, driven_canvas2};
pub use driven_value::{Bound, Corner, DrivenElement, DrivenValue, Edge, MovementRange, Settled};
pub(crate) use driven_value::{Command, ElementBinding, NamedValues, NodeBinding, ValueIds};
pub(crate) use engine::Engine;
pub use environment::{Environment, LayoutDirection, SafeAreaElement, WindowInsets};
pub use focus_within::FocusWithinElement;
pub use font_variations::FontVariations;
pub use frame_handle::{FrameElement, FrameHandle, FrameLength};
pub(crate) use frame_handle::{FrameIds, follow_in, follow_length};
pub use gestures::{DoubleTapEvent, GestureElement, LongPressEvent};
/// Makes a function the app's entry point on Android: the host runs it once per process, on the
/// app thread.
///
/// The function creates the [`Application`](crate::Application) and runs it, as `main` does on
/// desktop, so it does not return. The app's crate is built as a `cdylib`, which the host's
/// `Activity` loads by name. A library without an entry point fails to load, with an
/// `UnsatisfiedLinkError` that names `gpui_android_main`.
///
/// Built for `wasm32-unknown-unknown`, the function is the entry point of a guest: its
/// `gpui_android_start` export runs it once, and it returns once the app has launched. See
/// [`wasm`].
///
/// ```no_run
/// use gpui::Application;
///
/// #[gpui::android::main]
/// fn main() {
/// 	Application::new().run(|_cx| {
/// 		// Open the app's window.
/// 	});
/// }
/// ```
///
/// Built for another target, such as a desktop that runs the app's tests, the crate exports
/// nothing, so the attribute stays on the function there too, and one binary can link the crates
/// of several apps.
#[doc(inline)]
pub use gpui_android_macros::main;
pub use gpui_android_wire as wire;
pub use gpui_android_wire::{
	AnchorAlign, AnchorSide, AttachmentId, BatchSeq, ClickSource, CollectionInfo,
	CollectionItemInfo, ImageCachePolicy, ImageLoad, InlineAlignment, LiveRegion, NodeId,
	PointerAction, PointerPhase, PointerTool, Repeat, Role, Sides, Toggled, ValueId,
};
pub use group_focus::GroupFocusElement;
pub use host::{Clipboard, Fonts, Host, TextLayouts};
pub use host_calendar::HostCalendar;
pub use host_event::HostEvent;
pub use host_request::{
	HostBytes, HostCall, HostError, HostItems, HostMethod, HostRequest, HostStream, RequestId,
};
pub(crate) use host_request::{HostRequests, HostValue};
pub use host_strings::HostStrings;
pub(crate) use host_view::HostView;
pub use host_view::HostViewElement;
pub(crate) use image_element::ImageRequest;
pub use image_element::{ImageElement, ImageLoadEvent};
pub use image_layer::ImageLayer;
pub use inline_element::{InlineElement, TextWithElements};
pub use inline_image::{InlineImage, StyledTextExt};
pub use intents::{
	CheckPermissions, Intent, Intents, MediaKind, PermissionStatus, PickFiles, PickMedia,
	RequestPermissions, Share,
};
pub use interactive_text::InteractiveTextExt;
pub use keyboard::KeyboardAvoidingElement;
pub use keyboard_options::{Capitalization, KeyboardOptions};
pub use keys::{KeyClaims, KeyId};
pub(crate) use list_element::ListLayout;
pub use list_element::{
	ListElement, ListScrollState, ListStateExt, RefreshEvent, RefreshIndicator, ReorderEvent,
	ScrollConfig, ScrollSnap, UniformListScrollHandleExt,
};
pub use live_text::LiveText;
pub(crate) use live_text::TextBinding;
pub use measured_element::MeasuredElement;
pub use media_session::{MediaAction, MediaSession, PlaybackState};
pub use memory_trims::{MemoryTrim, MemoryTrims};
pub use native_view::{NativeView, native_view};
pub use notifications::{
	CancelNotification, CreateNotificationChannel, DeleteNotificationChannel,
	NotificationImportance, NotificationStatus, PostNotification,
};
pub(crate) use overlay::{Anchor, AnchorOffset};
pub use overlay::{DismissEvent, Overlay, OverlayBehavior, overlay};
pub use paragraph::{Hyphens, LineBreak, TextDirection};
pub use passkey::{CreatePasskey, GetPasskey, PasskeySignIn};
pub use picture_in_picture::PictureInPicture;
pub(crate) use pinch::NodePinch;
pub use pinch::Pinch;
pub use pointer_event::{
	Pointer, PointerButtons, PointerClaim, PointerEvent, PointerEventElement, PointerOptions,
	PointerSample,
};
pub(crate) use prompt::ShowPrompt;
pub(crate) use queue::Message;
pub use queue::{AppGone, EventQueue, EventSender, Received, event_queue};
pub(crate) use render_cause::Notifier;
pub use render_cause::{Notification, NotifySource, RenderCause, ViewRender};
pub use ripple::RippleElement;
pub use saved_state::{RestoredState, SaveState};
pub use scroll_handle_ext::ScrollHandleExt;
pub use scroll_snap::ScrollSnapElement;
pub(crate) use selection_config::ChosenAction;
pub use selection_config::{SelectedText, SelectionConfig};
pub use storage::{AppDirs, Dirs, ReadPreference, ReadSecret, WritePreference, WriteSecret};
pub use styled_ext::{StyledExt, TileMode};
pub use svg_element::SvgElement;
pub(crate) use system_bars::SystemBars;
pub use system_bars::{SystemBarIcons, SystemBarsStyle};
pub(crate) use system_method::OpenUrl;
pub use system_method::{HapticFeedback, ToastDuration};
pub use system_palette::{SystemPalette, TonalPalette};
#[cfg(feature = "test-support")]
pub use test_app::TestApp;
pub use text_input::{
	AutofillHint, ImeAction, InputFilter, InputType, ReceivedContent, SelectionLayout, TextInput,
	TextInputEvent, TextInputState, text_input,
};
pub(crate) use text_input::{InputNode, TextChange, TextReport, byte_at};
pub(crate) use text_metrics::ReportedMetrics;
pub use text_metrics::TextMetrics;
pub use text_shadow::TextShadow;
pub(crate) use text_shadow::wire_shadows;
pub use touch_target::TouchTargetElement;
pub(crate) use trace_section::TraceSection;
pub use transition::{Animated, CubicBezier, Timing, TransitionElement};
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm::Instant;
pub use window_controls::ScreenOrientation;
pub(crate) use window_controls::SetFullscreen;
pub use window_ext::{TimedContent, WindowExt};
