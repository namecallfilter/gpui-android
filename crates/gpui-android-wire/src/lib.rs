//! The binary protocol between the gpui-android engine and its host.
//!
//! The engine describes each change to the view tree as a batch of ops. A batch is one buffer that
//! crosses to the host's thread whole, so the host only ever shows a complete tree state.
//!
//! # Format
//!
//! Integers and floats are little-endian and nothing is padded.
//!
//! ```text
//! batch       = version:u32 attachment:u32 seq:u32 op*
//! op          = code:u8 id:u32 body       the id of a node, or of a value for the value ops
//! Create      = kind:u8
//! SetProps    = entry* 0:u16
//! entry       = id:u16 value              sets the prop
//!             | (id | 0x8000):u16         resets the prop to its default
//!             | (id | 0x4000):u16 value:u32 mapping   binds the prop to a value
//! mapping     = count:u32 (number:f32 value)*   stops, for every prop that can be bound but Hidden and DisplayList
//!             | at:f32                    for Hidden
//!             | 0:u8 count:u32 number:f32 (easing from:value to:value number:f32)*   for 1D DisplayList: count stops, at least two, and the interval between each two
//!             | 1:u8 across:u32 grid_stops grid_stops (value value value value)*     for 2D DisplayList: along and across stops, then 4 corner lists per cell
//! grid_stops  = count:u32 number:f32* easing*   count stops, at least two, and count - 1 easings
//! easing      = x1:f32 y1:f32 x2:f32 y2:f32
//! SetChildren = count:u32 child:u32*
//! ScrollTo    = x:f32 y:f32
//! AnimateScrollTo = x:f32 y:f32 timing
//! ScrollToNode = target:u32 x:u8 y:u8          each a `RevealAt` code
//! ListSplice  = version:u32 start:u32 removed:u32 inserted:u32
//! ListRows    = start:u32 count:u32 row:u32*
//! ListScrollTo = version:u32 row:u32 offset:f32
//! ListAnimateScrollTo = version:u32 row:u32 offset:f32
//! ListScrollToStart = version:u32
//! ListWanted  = start:u32 end:u32
//! ListReveal  = version:u32 row:u32 at:u8      a `RevealAt` code
//! ListMove    = version:u32 from:u32 to:u32
//! ListAnimateReveal = version:u32 row:u32 at:u8   a `RevealAt` code
//! ListPauseFollowing = version:u32
//! ListScrollBy = distance:f32
//! SetText     = base:u32 forced:bool text:string start:u32 end:u32   the selection
//! Announce    = text:string
//! SetSystemBarIcons = status:option navigation:option   each a `SystemBarIcons` code, or none for a bar the app has not set
//! CreateValue = number:f32 source
//! SetValue    = number:f32
//! ObserveValue = observed:bool
//! Enter       = from:animated
//! AnimateValue = token:u32 target:f32 timing
//! string      = len:u32 utf8:u8*
//! runs        = count:u32 run*
//! run         = start:u32 end:u32 option* count:u32 text_shadow* option*   one option for each other field of a `TextRun`, in its order
//! image       = source:string width:option height:f32 font_scaled:bool background:option overlay:bool alignment:u8   the value of a run's `image`
//! brush       = 0:u8 color:u32                                     solid
//!             | 1:u8 angle:f32 brush_gradient                       linear
//!             | 2:u8 center_x:f32 center_y:f32 radius:f32 shape:u8 size:u8 brush_gradient   radial
//!             | 3:u8 fit:u8 tile:u8 opacity:f32 source:string area:option   image
//!             | 4:u8 start_x:f32 start_y:f32 end_x:f32 end_y:f32 brush_gradient   linear between two points
//!             | 5:u8 center_x:f32 center_y:f32 start_angle:f32 brush_gradient   sweep
//! brush_gradient = tile:u8 count:u32 (at:f32 color:u32)* area:option   at least two stops
//! area        = x:f32 y:f32 width:f32 height:f32
//! text_shadow = color:u32 x:f32 y:f32 blur:f32   one of a run's `shadows`
//! shadows     = count:u32 shadow*
//! shadow      = color:u32 x:f32 y:f32 blur:f32 spread:f32
//! outline     = width:f32 height:f32 rule:u8 count:u32 segment*
//! animated    = count:u32 (id:u16 value)*   each a prop that a transition can move
//! range       = min:f32 max:f32 value:f32
//! collection  = rows:u32 columns:u32
//! item        = row:u32 row_span:u32 column:u32 column_span:u32 heading:bool
//! source      = 0:u8 | 1:u8 period:f32 repeat:u8   free, or looping over `period` ms
//!             | 2:u8 axis:u8 | 3:u8 axis:u8 min:f32 max:f32   a scroll's offset, or its movement from `min` to `max`
//!             | 4:u8 press:timing release:timing   a press's, to 1 with `press` and back to 0 with `release`
//!             | 5:u8 settle:timing                 predictive back, settling with `settle`
//! values      = count:u32 value:u32*         the value of `ScrollValues`, `PressValues` and a drag's `presses`
//! drag        = kind:u8 axis:u8 value:u32 min:f32 max:f32 unit:u8 travel:f32 count:u32 snap:f32* settle:timing content:u8 presses:values velocity_threshold:option positional_threshold:option coast:option
//! pinch       = scale:option min:f32 max:f32 rotation:option x:option y:option min_x:f32 max_x:f32 min_y:f32 max_y:f32 coast:option   each value option the id of a value
//! timing      = kind:u8 duration:f32 x1:f32 y1:f32 x2:f32 y2:f32 stiffness:f32 damping_ratio:f32
//! bool        = 0:u8 | 1:u8
//! option      = 0:u8 | 1:u8 value
//! ```
//!
//! `Delete`, `SetRoot`, `ShowOverlay`, `Focus`, `Blur`, `FinishActivity`, `AttachAgain`, `HideKeyboard`, `RequestFrame`, `RequestDrawn`, `ListRefreshed` and `DeleteValue` have no body. Each prop has one value type, so a value carries
//! no tag, and one default ([`PropId::default_value`]), which a new node has for every prop.
//!
//! What the host tells the engine does not cross as bytes and is not defined here, apart from the
//! codes it carries, such as a [`ClickSource`] or a [`PointerPhase`], so that both sides are built
//! from one table. What the app's thread asks the host of a text's layout, and the answer, do cross as
//! bytes, as a [`TextLayoutRequest`] and a [`TextLayout`].
//!
//! # Examples
//!
//! ```
//! use gpui_android_wire::{
//! 	AttachmentId, Batch, BatchSeq, BatchWriter, Header, NodeId, NodeKind, Op, Prop, PropChange,
//! };
//!
//! let header = Header {
//! 	attachment: AttachmentId(1),
//! 	seq: BatchSeq(1),
//! };
//! let mut writer = BatchWriter::new(Vec::new(), header);
//! writer.create(NodeId(0), NodeKind::Text);
//! writer.set_props(NodeId(0), [PropChange::Set(Prop::Text("hello"))]);
//! writer.set_root(NodeId(0));
//! let bytes = writer.finish();
//!
//! let batch = Batch::parse(&bytes)?;
//! assert_eq!(batch.header(), header);
//! assert_eq!(batch.ops().count(), 3);
//! let Some(Op::SetProps { mut props, .. }) = batch.ops().nth(1) else {
//! 	panic!("the second op sets the text");
//! };
//! assert_eq!(props.next(), Some(PropChange::Set(Prop::Text("hello"))));
//! # Ok::<(), gpui_android_wire::DecodeError>(())
//! ```

mod accessibility;
mod animated_prop;
mod batch;
mod batch_writer;
mod binding;
mod blend_mode;
mod box_shadows;
mod brush;
mod click_source;
mod color_matrix;
mod decode_error;
mod display_list;
mod drag;
mod frame_length;
mod image_load;
#[cfg(test)]
mod kotlin;
mod outline;
mod pinch;
mod pointer_icon;
mod pointer_phase;
mod prop;
mod raw_pointer;
mod reader;
mod records;
mod rows;
mod sides;
mod source_rect;
mod stream;
mod svg_path;
mod system_bar_icons;
mod text_layout;
mod text_runs;
mod text_shadow;
mod timing;
mod transition;
mod value;
mod value_ids;
mod value_source;

pub use accessibility::{
	AccessibilityAction, CUSTOM_ACTION_SEPARATOR, CollectionInfo, CollectionItemInfo, LiveRegion,
	Role, Toggled, ValueRange,
};
pub use animated_prop::{AnimatedProp, AnimatedValues, AnimatedValuesBuf};
pub use batch::{
	AttachmentId, Batch, BatchSeq, Header, NodeId, NodeIds, NodeKind, Op, Ops, ValueId,
	WIRE_VERSION,
};
pub use batch_writer::BatchWriter;
pub use binding::{
	Binding, DrawingGrid, DrawingGridBuf, Drawings, DrawingsBuf, Easing, GridStops, GridStopsBuf,
	Interval, Mapping, MappingBuf, Stops, StopsBuf,
};
pub use blend_mode::BlendMode;
pub use box_shadows::{BoxShadow, BoxShadows, BoxShadowsBuf};
pub use brush::{
	Brush, BrushArea, BrushCircle, BrushGradient, BrushImage, BrushLine, BrushPattern, BrushSweep,
	ColorStop, ColorStops, ColorStopsBuf, PatternShape, RadialShape, RadialSize, StopOffsets,
	StopOffsetsBuf,
};
pub use click_source::ClickSource;
pub use color_matrix::{ColorMatrix, ColorMatrixBuf};
pub use decode_error::{DecodeError, DecodeErrorKind};
pub use display_list::{
	ClipRect, Command, CommandRect, DisplayList, DisplayListBuf, FillRule, Floats, ImageRect,
	LineCap, LineJoin, NonNegative, Quad, QuadShadow, Segment, Segments, Stroke, TextLine,
	Transform,
};
pub use drag::{ContentScroll, Drag, DragKind, SnapPoints, SnapPointsBuf, TravelUnit};
pub use frame_length::{FrameId, FrameLength, FrameLengths, FrameLengthsBuf, FrameQuantity};
pub use image_load::ImageLoad;
pub use outline::{Outline, OutlineBuf};
pub use pinch::Pinch;
pub use pointer_icon::PointerIcon;
pub use pointer_phase::PointerPhase;
pub use prop::{Prop, PropChange, PropId, Props};
pub use raw_pointer::{HitSlop, LongPress, PointerAction, PointerTool, RawPointer};
pub use records::{Records, RecordsBuf};
pub use rows::{RowIndices, RowIndicesBuf, Rows};
pub use sides::Sides;
pub use source_rect::SourceRect;
pub use stream::{BatchReader, PropHeader, PropReader, StreamOp};
pub use svg_path::SvgPath;
pub use system_bar_icons::SystemBarIcons;
pub use text_layout::{
	LaidCharacter, LaidCharacters, LaidCharactersBuf, LaidLine, LaidLines, LaidLinesBuf,
	TextLayout, TextLayoutRequest,
};
pub use text_runs::{
	ImageLayer, ImageLayers, ImageLayersBuf, ImageStack, InlineImage, TextDecoration, TextRange,
	TextRanges, TextRangesBuf, TextRun, TextRuns, TextRunsBuf,
};
pub use text_shadow::{TextShadow, TextShadows, TextShadowsBuf};
pub use timing::{Timing, TimingKind};
pub use transition::{Transition, Transitions, TransitionsBuf};
pub use value::{
	AlignContent, AlignItems, AnchorAlign, AnchorSide, DefiniteLength, Display, Edge,
	EllipsisPlace, FlexDirection, FlexWrap, GridPlacement, ImageCachePolicy, ImeAction,
	InlineAlignment, InputType, KeyboardFlag, Length, LineBreak, ListAlignment, ListSnap,
	ObjectFit, Overflow, PointerEvents, Position, RevealAt, Rgba, TextAlign, TextDirection,
	TileMode,
};
pub use value_ids::{ValueIds, ValueIdsBuf};
pub use value_source::{Axis, Repeat, ValueSource};
