use std::iter;
use std::marker::PhantomData;

use gpui_android_wire::{self as wire, DefiniteLength, Length, Prop, PropId, Sides};
use taffy::style_helpers::{TaffyGridLine, TaffyGridSpan, flex};
use taffy::{
	AlignContent, AlignItems, AlignSelf, BlockContainerStyle, BlockItemStyle, BoxGenerationMode,
	CoreStyle, Dimension, Display, FlexDirection, FlexWrap, FlexboxContainerStyle,
	FlexboxItemStyle, GenericGridTemplateComponent, GenericRepetition, GridContainerStyle,
	GridItemStyle, GridPlacement, GridTemplateArea, JustifyContent, LengthPercentage,
	LengthPercentageAuto, Line, OofItemStyle, Overflow, Point, Position, Rect, RepetitionCount,
	Size, TemplateLineNames, TrackSizingFunction,
};

/// Compact `Copy` layout style stored directly on each node with zero heap allocations, including
/// CSS Grid containers (`repeat(count, minmax(0, 1fr))` tracks are synthesized lazily on demand).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayoutStyle {
	pub(crate) display: Display,
	pub(crate) position: Position,
	pub(crate) overflow: Point<Overflow>,
	pub(crate) flex_direction: FlexDirection,
	pub(crate) flex_wrap: FlexWrap,
	pub(crate) align_items: AlignItems,
	pub(crate) align_self: Option<AlignSelf>,
	pub(crate) align_content: AlignContent,
	pub(crate) justify_content: JustifyContent,
	pub(crate) flex_grow: f32,
	pub(crate) flex_shrink: f32,
	pub(crate) flex_basis: Dimension,
	pub(crate) size: Size<Dimension>,
	pub(crate) min_size: Size<LengthPercentageAuto>,
	pub(crate) max_size: Size<LengthPercentageAuto>,
	pub(crate) aspect_ratio: Option<f32>,
	pub(crate) inset: Rect<LengthPercentageAuto>,
	pub(crate) margin: Rect<LengthPercentageAuto>,
	pub(crate) padding: Rect<LengthPercentage>,
	pub(crate) border: Rect<LengthPercentage>,
	pub(crate) gap: Size<LengthPercentage>,
	pub(crate) grid_columns: Option<u16>,
	pub(crate) grid_rows: Option<u16>,
	pub(crate) grid_column: Line<wire::GridPlacement>,
	pub(crate) grid_row: Line<wire::GridPlacement>,
	/// Whether the node is a list that is as long as its rows.
	pub(crate) infers_length: bool,
}

impl LayoutStyle {
	/// Every wire prop at its default value (matching [`PropId::default_value`] at any density).
	pub(crate) const DEFAULT: Self = Self {
		display: Display::Block,
		position: Position::Relative,
		overflow: Point {
			x: Overflow::Visible,
			y: Overflow::Visible,
		},
		flex_direction: FlexDirection::Row,
		flex_wrap: FlexWrap::NoWrap,
		align_items: AlignItems::NORMAL,
		align_self: None,
		align_content: AlignContent::NORMAL,
		justify_content: JustifyContent::NORMAL,
		flex_grow: 0.,
		flex_shrink: 1.,
		flex_basis: Dimension::auto(),
		size: Size::auto(),
		min_size: Size::auto(),
		max_size: Size::auto(),
		aspect_ratio: None,
		inset: Rect::auto(),
		margin: Rect::zero(),
		padding: Rect::zero(),
		border: Rect::zero(),
		gap: Size::zero(),
		grid_columns: None,
		grid_rows: None,
		grid_column: Line {
			start: wire::GridPlacement::Auto,
			end: wire::GridPlacement::Auto,
		},
		grid_row: Line {
			start: wire::GridPlacement::Auto,
			end: wire::GridPlacement::Auto,
		},
		infers_length: false,
	};
}

impl Default for LayoutStyle {
	fn default() -> Self {
		Self::DEFAULT
	}
}

/// Zero-allocation `repeat(count, minmax(0, 1fr))` repetition for [`GridContainerStyle`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct EvenTracks(u16);

/// Empty line-name iterator for [`GridContainerStyle`] and [`GenericRepetition`].
#[derive(Debug, Clone)]
pub(crate) struct EmptyLineNames<'a>(PhantomData<&'a String>);

impl<'a> Iterator for EmptyLineNames<'a> {
	type Item = iter::Empty<&'a String>;

	fn next(&mut self) -> Option<Self::Item> {
		None
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		(0, Some(0))
	}
}

impl ExactSizeIterator for EmptyLineNames<'_> {}

impl<'a> TemplateLineNames<'a, String> for EmptyLineNames<'a> {
	type LineNameSet<'b>
		= iter::Empty<&'b String>
	where
		Self: 'b;
}

impl GenericRepetition for EvenTracks {
	type CustomIdent = String;
	type RepetitionTrackList<'a>
		= iter::Once<TrackSizingFunction>
	where
		Self: 'a;
	type TemplateLineNames<'a>
		= EmptyLineNames<'a>
	where
		Self: 'a;

	#[inline]
	fn count(&self) -> RepetitionCount {
		RepetitionCount::Count(self.0)
	}

	#[inline]
	fn tracks(&self) -> Self::RepetitionTrackList<'_> {
		iter::once(flex(1.0_f32))
	}

	#[inline]
	fn lines_names(&self) -> Self::TemplateLineNames<'_> {
		EmptyLineNames(PhantomData)
	}
}

impl CoreStyle for LayoutStyle {
	type CustomIdent = String;

	#[inline]
	fn box_generation_mode(&self) -> BoxGenerationMode {
		match self.display {
			Display::None => BoxGenerationMode::None,
			Display::Block | Display::FlowRoot | Display::Flex | Display::Grid => {
				BoxGenerationMode::Normal
			}
		}
	}

	#[inline]
	fn is_block(&self) -> bool {
		matches!(self.display, Display::Block)
	}

	/// A list scrolls whatever its props say. While it takes no length from its rows, there is
	/// nothing in it that this would let it be shorter than.
	#[inline]
	fn overflow(&self) -> Point<Overflow> {
		if self.infers_length {
			return Point {
				x: Overflow::Scroll,
				y: Overflow::Scroll,
			};
		}
		self.overflow
	}

	#[inline]
	fn position(&self) -> Position {
		self.position
	}

	#[inline]
	fn inset(&self) -> Rect<LengthPercentageAuto> {
		self.inset
	}

	#[inline]
	fn size(&self) -> Size<Dimension> {
		self.size
	}

	#[inline]
	fn min_size(&self) -> Size<LengthPercentageAuto> {
		self.min_size
	}

	#[inline]
	fn max_size(&self) -> Size<LengthPercentageAuto> {
		self.max_size
	}

	#[inline]
	fn aspect_ratio(&self) -> Option<f32> {
		self.aspect_ratio
	}

	#[inline]
	fn margin(&self) -> Rect<LengthPercentageAuto> {
		self.margin
	}

	#[inline]
	fn padding(&self) -> Rect<LengthPercentage> {
		self.padding
	}

	#[inline]
	fn border(&self) -> Rect<LengthPercentage> {
		self.border
	}
}

impl OofItemStyle for LayoutStyle {
	#[inline]
	fn align_self(&self) -> Option<AlignSelf> {
		self.align_self
	}

	#[inline]
	fn grid_row(&self) -> Line<GridPlacement<Self::CustomIdent>> {
		grid_line(self.grid_row)
	}

	#[inline]
	fn grid_column(&self) -> Line<GridPlacement<Self::CustomIdent>> {
		grid_line(self.grid_column)
	}
}

impl BlockContainerStyle for LayoutStyle {
	#[inline]
	fn align_content(&self) -> AlignContent {
		self.align_content
	}
}

impl BlockItemStyle for LayoutStyle {
	#[inline]
	fn align_self(&self) -> Option<AlignSelf> {
		self.align_self
	}

	#[inline]
	fn align_content(&self) -> AlignContent {
		self.align_content
	}
}

impl FlexboxContainerStyle for LayoutStyle {
	#[inline]
	fn flex_direction(&self) -> FlexDirection {
		self.flex_direction
	}

	#[inline]
	fn flex_wrap(&self) -> FlexWrap {
		self.flex_wrap
	}

	#[inline]
	fn gap(&self) -> Size<LengthPercentage> {
		self.gap
	}

	#[inline]
	fn align_content(&self) -> AlignContent {
		self.align_content
	}

	#[inline]
	fn align_items(&self) -> AlignItems {
		self.align_items
	}

	#[inline]
	fn justify_content(&self) -> JustifyContent {
		self.justify_content
	}
}

impl FlexboxItemStyle for LayoutStyle {
	#[inline]
	fn flex_basis(&self) -> Dimension {
		self.flex_basis
	}

	#[inline]
	fn flex_grow(&self) -> f32 {
		self.flex_grow
	}

	#[inline]
	fn flex_shrink(&self) -> f32 {
		self.flex_shrink
	}

	#[inline]
	fn align_self(&self) -> Option<AlignSelf> {
		self.align_self
	}
}

impl GridContainerStyle for LayoutStyle {
	type AutoTrackList<'a>
		= iter::Empty<TrackSizingFunction>
	where
		Self: 'a;
	type GridTemplateAreas<'a>
		= iter::Empty<GridTemplateArea<String>>
	where
		Self: 'a;
	type Repetition<'a>
		= EvenTracks
	where
		Self: 'a;
	type TemplateLineNames<'a>
		= EmptyLineNames<'a>
	where
		Self: 'a;
	type TemplateTrackList<'a>
		= iter::Once<GenericGridTemplateComponent<String, EvenTracks>>
	where
		Self: 'a;

	#[inline]
	fn grid_template_rows(&self) -> Option<Self::TemplateTrackList<'_>> {
		self.grid_rows
			.map(|count| iter::once(GenericGridTemplateComponent::Repeat(EvenTracks(count))))
	}

	#[inline]
	fn grid_template_columns(&self) -> Option<Self::TemplateTrackList<'_>> {
		self.grid_columns
			.map(|count| iter::once(GenericGridTemplateComponent::Repeat(EvenTracks(count))))
	}

	#[inline]
	fn grid_auto_rows(&self) -> Self::AutoTrackList<'_> {
		iter::empty()
	}

	#[inline]
	fn grid_auto_columns(&self) -> Self::AutoTrackList<'_> {
		iter::empty()
	}

	#[inline]
	fn grid_template_areas(&self) -> Option<Self::GridTemplateAreas<'_>> {
		None
	}

	#[inline]
	fn grid_template_area_row_count(&self) -> u16 {
		0
	}

	#[inline]
	fn grid_template_area_column_count(&self) -> u16 {
		0
	}

	#[inline]
	fn grid_template_column_names(&self) -> Option<Self::TemplateLineNames<'_>> {
		None
	}

	#[inline]
	fn grid_template_row_names(&self) -> Option<Self::TemplateLineNames<'_>> {
		None
	}

	#[inline]
	fn gap(&self) -> Size<LengthPercentage> {
		self.gap
	}

	#[inline]
	fn align_content(&self) -> AlignContent {
		self.align_content
	}

	#[inline]
	fn justify_content(&self) -> JustifyContent {
		self.justify_content
	}

	#[inline]
	fn align_items(&self) -> AlignItems {
		self.align_items
	}
}

impl GridItemStyle for LayoutStyle {
	#[inline]
	fn grid_row(&self) -> Line<GridPlacement<Self::CustomIdent>> {
		grid_line(self.grid_row)
	}

	#[inline]
	fn grid_column(&self) -> Line<GridPlacement<Self::CustomIdent>> {
		grid_line(self.grid_column)
	}

	#[inline]
	fn align_self(&self) -> Option<AlignSelf> {
		self.align_self
	}
}

/// How [`LayoutTree`](crate::LayoutTree) handles a streamed `Set(PropId)` entry before decoding
/// its payload bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamProp {
	/// Decode the prop's value and apply it directly to [`LayoutStyle`].
	DecodeStyle,
	/// Decode the prop's value (list/safe-area meta, driven values, or frame props).
	Decode,
	/// Skip the prop's bytes and mark measured content dirty.
	SkipContent,
	/// Skip the prop's bytes and clear any loaded image size on an image node.
	SkipImage,
	/// Skip the prop's bytes; layout does not read its value.
	Skip,
}

/// Classifies `id` for single-pass streaming without decoding the prop's payload.
#[expect(
	clippy::too_many_lines,
	reason = "exhaustive prop classification for fast-skipping"
)]
#[must_use]
pub(crate) fn classify(id: PropId) -> StreamProp {
	match id {
		PropId::Display
		| PropId::FlexDirection
		| PropId::FlexGrow
		| PropId::FlexShrink
		| PropId::Width
		| PropId::Height
		| PropId::PaddingTop
		| PropId::PaddingRight
		| PropId::PaddingBottom
		| PropId::PaddingLeft
		| PropId::MarginTop
		| PropId::MarginRight
		| PropId::MarginBottom
		| PropId::MarginLeft
		| PropId::ColumnGap
		| PropId::RowGap
		| PropId::AlignItems
		| PropId::AlignSelf
		| PropId::AlignContent
		| PropId::JustifyContent
		| PropId::FlexWrap
		| PropId::FlexBasis
		| PropId::MinWidth
		| PropId::MinHeight
		| PropId::MaxWidth
		| PropId::MaxHeight
		| PropId::AspectRatio
		| PropId::Position
		| PropId::OverflowX
		| PropId::OverflowY
		| PropId::InsetTop
		| PropId::InsetRight
		| PropId::InsetBottom
		| PropId::InsetLeft
		| PropId::BorderTopWidth
		| PropId::BorderRightWidth
		| PropId::BorderBottomWidth
		| PropId::BorderLeftWidth
		| PropId::GridColumns
		| PropId::GridRows
		| PropId::GridColumnStart
		| PropId::GridColumnEnd
		| PropId::GridRowStart
		| PropId::GridRowEnd
		| PropId::ListInfersLength => StreamProp::DecodeStyle,
		PropId::SafeAreaPadding
		| PropId::AvoidKeyboard
		| PropId::BorderOverlay
		| PropId::ListAxis
		| PropId::ListPaged
		| PropId::RowHeightEstimate
		| PropId::ListContentPaddingStart
		| PropId::ListContentPaddingEnd
		| PropId::ListContentPaddingAlongStart
		| PropId::ListContentPaddingAlongEnd
		| PropId::ListItemGap
		| PropId::ScrollValues
		| PropId::PressValues
		| PropId::Drag
		| PropId::DragAcross
		| PropId::Pinch
		| PropId::BackValue
		| PropId::TrackedFrame
		| PropId::FrameLengths
		| PropId::TranslateX
		| PropId::TranslateY
		| PropId::TranslateXRelativeTo
		| PropId::TranslateYRelativeTo
		| PropId::BorderGapLength
		| PropId::ListRefreshOffset => StreamProp::Decode,
		PropId::Text
		| PropId::TextSize
		| PropId::FontWeight
		| PropId::FontItalic
		| PropId::FontFamily
		| PropId::LineHeight
		| PropId::LetterSpacing
		| PropId::TextWrap
		| PropId::TextEllipsis
		| PropId::EllipsisPlace
		| PropId::EllipsisText
		| PropId::TextHyphens
		| PropId::TextLineBreak
		| PropId::FontFeatureSettings
		| PropId::FontVariationSettings
		| PropId::LineClamp
		| PropId::TextRuns
		| PropId::Hint
		| PropId::MultiLine
		| PropId::InputType
		| PropId::NativeViewName
		| PropId::NativeViewArguments => StreamProp::SkipContent,
		PropId::ImageSource => StreamProp::SkipImage,
		PropId::Background
		| PropId::BackgroundBrush
		| PropId::BorderBrush
		| PropId::ClipShape
		| PropId::MaskBrush
		| PropId::Layer
		| PropId::BlendMode
		| PropId::ColorMatrix
		| PropId::TextColor
		| PropId::Clickable
		| PropId::Ripple
		| PropId::RippleUnbounded
		| PropId::ViewDecorators
		| PropId::RenderEffect
		| PropId::BlurTileMode
		| PropId::OverlayModal
		| PropId::AnchorSide
		| PropId::AnchorAlign
		| PropId::OverlayOrder
		| PropId::OverlayEdgeMarginX
		| PropId::OverlayEdgeMarginY
		| PropId::PointerEvents
		| PropId::ListAlignment
		| PropId::ListLanes
		| PropId::ListLaneGap
		| PropId::ListStaggered
		| PropId::ListRefreshable
		| PropId::ListRefreshing
		| PropId::ListRefreshColor
		| PropId::ListRefreshContainerColor
		| PropId::ListRefreshLabel
		| PropId::ListStickyHeaders
		| PropId::ListFullSpanRows
		| PropId::ListAnimated
		| PropId::ListReorderable
		| PropId::ListReorderableRows
		| PropId::TextAlign
		| PropId::TextDirection
		| PropId::Underline
		| PropId::Strikethrough
		| PropId::TextBackground
		| PropId::TextBrush
		| PropId::ObjectFit
		| PropId::Grayscale
		| PropId::ImageSourceRect
		| PropId::ImageRequest
		| PropId::SvgPreservesColors
		| PropId::SvgObjectFit
		| PropId::SvgDocument
		| PropId::SvgPath
		| PropId::BorderColor
		| PropId::Opacity
		| PropId::BoxShadows
		| PropId::Hidden
		| PropId::Focusable
		| PropId::ImeAction
		| PropId::BackHandler
		| PropId::CursorColor
		| PropId::SelectionColor
		| PropId::ReadOnly
		| PropId::InputDisabled
		| PropId::ScrollSnapOffsets
		| PropId::TopLeftRadius
		| PropId::TopRightRadius
		| PropId::BottomRightRadius
		| PropId::BottomLeftRadius
		| PropId::ScaleX
		| PropId::ScaleY
		| PropId::Rotation
		| PropId::Transitions
		| PropId::Pressed
		| PropId::Focused
		| PropId::DuplicatesParentState
		| PropId::DefaultFocusHighlight
		| PropId::Occlude
		| PropId::DragHandle
		| PropId::LongPressable
		| PropId::DoubleTappable
		| PropId::TabIndex
		| PropId::TabGroup
		| PropId::TabStop
		| PropId::Hovered
		| PropId::ReportsHover
		| PropId::Exit
		| PropId::TouchTarget
		| PropId::HitSlop
		| PropId::RawPointer
		| PropId::Elevation
		| PropId::Blur
		| PropId::BorderGapEdge
		| PropId::BorderGapStart
		| PropId::ReportsImageLoad
		| PropId::ImageCachePolicy
		| PropId::AutoMirrored
		| PropId::AccessibilityLabel
		| PropId::AccessibilityRole
		| PropId::Checked
		| PropId::Selected
		| PropId::Expanded
		| PropId::Disabled
		| PropId::ValueRange
		| PropId::StateDescription
		| PropId::SelectableGroup
		| PropId::Adjustable
		| PropId::LiveRegion
		| PropId::PaneTitle
		| PropId::CustomActions
		| PropId::RoleDescription
		| PropId::MergeDescendants
		| PropId::TraversalBefore
		| PropId::TraversalAfter
		| PropId::CollectionInfo
		| PropId::CollectionItemInfo
		| PropId::ListOverscroll
		| PropId::ListNestedScrolling
		| PropId::ListSnap
		| PropId::ListScrollStateReported
		| PropId::ListRefreshValues
		| PropId::ListRefreshIndicator
		| PropId::ListFollowsEnd
		| PropId::OverlayTrapsFocus
		| PropId::AnchorOffsetAlong
		| PropId::AnchorOffsetAway
		| PropId::OverlayZIndex
		| PropId::Dismissable
		| PropId::AccessibilityError
		| PropId::AccessibilityHidden
		| PropId::HintColor
		| PropId::AutofillHints
		| PropId::ClickableRanges
		| PropId::LongPressRanges
		| PropId::Selectable
		| PropId::SelectionActions
		| PropId::TestTag
		| PropId::InputMask
		| PropId::InlineAt
		| PropId::DebugName
		| PropId::ScrollbarColor
		| PropId::ClickLabel
		| PropId::LongPressLabel
		| PropId::KeyboardFlags
		| PropId::AndroidInputTypeFlags
		| PropId::AndroidImeFlags
		| PropId::MaxLength
		| PropId::AllowedCharacters
		| PropId::ReceivedContentTypes
		| PropId::TextInputCustomizers
		| PropId::NativeViewKey
		| PropId::ReportsLayout
		| PropId::ReportsLayoutInWindow
		| PropId::ReportsTextLayout
		| PropId::ReportsScrollLayout
		| PropId::ReportsSelectionLayout
		| PropId::DisplayList => StreamProp::Skip,
	}
}

/// What a prop means to layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
	/// Layout does not depend on the prop.
	None,
	/// The prop is part of the node's style.
	Style,
	/// The prop changes what a measured node measures.
	Content,
	/// The prop says which image an image node shows.
	Image,
	/// The prop says at which sides the node is padded by the safe area.
	SafeArea(Sides),
	/// The prop says whether the node avoids the keyboard.
	Keyboard(bool),
	/// The prop says whether the node's border is an overlay, which takes no room.
	BorderOverlay(bool),
	/// The prop says which way a list lays its rows out.
	ListAxis(wire::Axis),
	/// The prop says whether a list lays each of its rows out at the list's size.
	ListPaged(bool),
	/// The prop says how long a list's rows are, or how far apart or from the list's edges.
	ListLength,
}

/// Sets `prop` in `style` if it is a layout prop, and says which kind of prop it is.
///
/// Lengths in dp become pixels at `density` pixels to the dp.
pub(crate) fn apply(style: &mut LayoutStyle, prop: Prop<'_>, density: f32) -> Effect {
	match prop {
		Prop::Display(kind) => style.display = display(kind),
		Prop::FlexDirection(direction) => style.flex_direction = flex_direction(direction),
		Prop::FlexGrow(grow) => style.flex_grow = grow,
		Prop::FlexShrink(shrink) => style.flex_shrink = shrink,
		Prop::Width(width) => style.size.width = dimension(width, density),
		Prop::Height(height) => style.size.height = dimension(height, density),
		Prop::PaddingTop(padding) => style.padding.top = length_percentage(padding, density),
		Prop::PaddingRight(padding) => style.padding.right = length_percentage(padding, density),
		Prop::PaddingBottom(padding) => style.padding.bottom = length_percentage(padding, density),
		Prop::PaddingLeft(padding) => style.padding.left = length_percentage(padding, density),
		Prop::MarginTop(margin) => style.margin.top = length_percentage_auto(margin, density),
		Prop::MarginRight(margin) => style.margin.right = length_percentage_auto(margin, density),
		Prop::MarginBottom(margin) => style.margin.bottom = length_percentage_auto(margin, density),
		Prop::MarginLeft(margin) => style.margin.left = length_percentage_auto(margin, density),
		Prop::ColumnGap(gap) => style.gap.width = length_percentage(gap, density),
		Prop::RowGap(gap) => style.gap.height = length_percentage(gap, density),
		Prop::AlignItems(align) => {
			style.align_items = align.map_or(AlignItems::NORMAL, align_items);
		}
		Prop::AlignSelf(align) => style.align_self = align.map(align_items),
		Prop::AlignContent(align) => {
			style.align_content = align.map_or(AlignContent::NORMAL, align_content);
		}
		Prop::JustifyContent(justify) => {
			style.justify_content = justify.map_or(AlignContent::NORMAL, align_content);
		}
		Prop::FlexWrap(wrap) => style.flex_wrap = flex_wrap(wrap),
		Prop::FlexBasis(basis) => style.flex_basis = dimension(basis, density),
		Prop::MinWidth(width) => style.min_size.width = length_percentage_auto(width, density),
		Prop::MinHeight(height) => style.min_size.height = length_percentage_auto(height, density),
		Prop::MaxWidth(width) => style.max_size.width = length_percentage_auto(width, density),
		Prop::MaxHeight(height) => style.max_size.height = length_percentage_auto(height, density),
		Prop::AspectRatio(ratio) => style.aspect_ratio = ratio,
		Prop::Position(kind) => style.position = position(kind),
		Prop::OverflowX(axis) => style.overflow.x = overflow(axis),
		Prop::OverflowY(axis) => style.overflow.y = overflow(axis),
		Prop::InsetTop(inset) => style.inset.top = length_percentage_auto(inset, density),
		Prop::InsetRight(inset) => style.inset.right = length_percentage_auto(inset, density),
		Prop::InsetBottom(inset) => style.inset.bottom = length_percentage_auto(inset, density),
		Prop::InsetLeft(inset) => style.inset.left = length_percentage_auto(inset, density),
		Prop::BorderTopWidth(width) => style.border.top = pixels(width, density),
		Prop::BorderRightWidth(width) => style.border.right = pixels(width, density),
		Prop::BorderBottomWidth(width) => style.border.bottom = pixels(width, density),
		Prop::BorderLeftWidth(width) => style.border.left = pixels(width, density),
		Prop::GridColumns(count) => style.grid_columns = count,
		Prop::GridRows(count) => style.grid_rows = count,
		Prop::GridColumnStart(start) => style.grid_column.start = start,
		Prop::GridColumnEnd(end) => style.grid_column.end = end,
		Prop::GridRowStart(start) => style.grid_row.start = start,
		Prop::GridRowEnd(end) => style.grid_row.end = end,
		Prop::ListInfersLength(infers) => style.infers_length = infers,
		Prop::Text(_)
		| Prop::TextSize(_)
		| Prop::FontWeight(_)
		| Prop::FontItalic(_)
		| Prop::FontFamily(_)
		| Prop::LineHeight(_)
		| Prop::LetterSpacing(_)
		| Prop::TextWrap(_)
		| Prop::TextEllipsis(_)
		| Prop::EllipsisPlace(_)
		| Prop::EllipsisText(_)
		| Prop::TextHyphens(_)
		| Prop::TextLineBreak(_)
		| Prop::FontFeatureSettings(_)
		| Prop::FontVariationSettings(_)
		| Prop::LineClamp(_)
		| Prop::TextRuns(_)
		| Prop::Hint(_)
		| Prop::MultiLine(_)
		| Prop::InputType(_)
		| Prop::NativeViewName(_)
		| Prop::NativeViewArguments(_) => return Effect::Content,
		Prop::ImageSource(_) => return Effect::Image,
		Prop::SafeAreaPadding(pads) => return Effect::SafeArea(pads),
		Prop::AvoidKeyboard(avoids) => return Effect::Keyboard(avoids),
		Prop::BorderOverlay(overlays) => return Effect::BorderOverlay(overlays),
		Prop::ListAxis(axis) => return Effect::ListAxis(axis),
		Prop::ListPaged(paged) => return Effect::ListPaged(paged),
		Prop::RowHeightEstimate(_)
		| Prop::ListContentPaddingStart(_)
		| Prop::ListContentPaddingEnd(_)
		| Prop::ListContentPaddingAlongStart(_)
		| Prop::ListContentPaddingAlongEnd(_)
		| Prop::ListItemGap(_) => return Effect::ListLength,
		non_layout_props!() => return Effect::None,
	}
	Effect::Style
}

macro_rules! non_layout_props {
	() => {
		Prop::Background(_)
			| Prop::BackgroundBrush(_)
			| Prop::BorderBrush(_)
			| Prop::ClipShape(_)
			| Prop::MaskBrush(_)
			| Prop::Layer(_)
			| Prop::BlendMode(_)
			| Prop::ColorMatrix(_)
			| Prop::TextColor(_)
			| Prop::Clickable(_)
			| Prop::Ripple(_)
			| Prop::RippleUnbounded(_)
			| Prop::ViewDecorators(_)
			| Prop::RenderEffect(_)
			| Prop::BlurTileMode(_)
			| Prop::OverlayModal(_)
			| Prop::AnchorSide(_)
			| Prop::AnchorAlign(_)
			| Prop::OverlayOrder(_)
			| Prop::OverlayEdgeMarginX(_)
			| Prop::OverlayEdgeMarginY(_)
			| Prop::PointerEvents(_)
			| Prop::ListAlignment(_)
			| Prop::ListLanes(_)
			| Prop::ListLaneGap(_)
			| Prop::ListStaggered(_)
			| Prop::ListRefreshable(_)
			| Prop::ListRefreshing(_)
			| Prop::ListRefreshOffset(_)
			| Prop::ListRefreshColor(_)
			| Prop::ListRefreshContainerColor(_)
			| Prop::ListRefreshLabel(_)
			| Prop::ListStickyHeaders(_)
			| Prop::ListFullSpanRows(_)
			| Prop::ListAnimated(_)
			| Prop::ListReorderable(_)
			| Prop::ListReorderableRows(_)
			| Prop::TextAlign(_)
			| Prop::TextDirection(_)
			| Prop::Underline(_)
			| Prop::Strikethrough(_)
			| Prop::TextBackground(_)
			| Prop::TextBrush(_)
			| Prop::ObjectFit(_)
			| Prop::Grayscale(_)
			| Prop::ImageSourceRect(_)
			| Prop::ImageRequest(_)
			| Prop::SvgPreservesColors(_)
			| Prop::SvgObjectFit(_)
			| Prop::SvgDocument(_)
			| Prop::SvgPath(_)
			| Prop::BorderColor(_)
			| Prop::Opacity(_)
			| Prop::BoxShadows(_)
			| Prop::Hidden(_)
			| Prop::Focusable(_)
			| Prop::ImeAction(_)
			| Prop::BackHandler(_)
			| Prop::CursorColor(_)
			| Prop::SelectionColor(_)
			| Prop::ReadOnly(_)
			| Prop::InputDisabled(_)
			| Prop::ScrollValues(_)
			| Prop::ScrollSnapOffsets(_)
			| Prop::PressValues(_)
			| Prop::Drag(_)
			| Prop::BackValue(_)
			| Prop::TopLeftRadius(_)
			| Prop::TopRightRadius(_)
			| Prop::BottomRightRadius(_)
			| Prop::BottomLeftRadius(_)
			| Prop::TranslateX(_)
			| Prop::TranslateY(_)
			| Prop::TranslateXRelativeTo(_)
			| Prop::TranslateYRelativeTo(_)
			| Prop::ScaleX(_)
			| Prop::ScaleY(_)
			| Prop::Rotation(_)
			| Prop::Transitions(_)
			| Prop::Pressed(_)
			| Prop::Focused(_)
			| Prop::DuplicatesParentState(_)
			| Prop::DefaultFocusHighlight(_)
			| Prop::Occlude(_)
			| Prop::DragHandle(_)
			| Prop::LongPressable(_)
			| Prop::DoubleTappable(_)
			| Prop::DragAcross(_)
			| Prop::Pinch(_)
			| Prop::TabIndex(_)
			| Prop::TabGroup(_)
			| Prop::TabStop(_)
			| Prop::Hovered(_)
			| Prop::ReportsHover(_)
			| Prop::Exit(_)
			| Prop::TouchTarget(_)
			| Prop::HitSlop(_)
			| Prop::RawPointer(_)
			| Prop::Elevation(_)
			| Prop::Blur(_)
			| Prop::BorderGapEdge(_)
			| Prop::BorderGapStart(_)
			| Prop::BorderGapLength(_)
			| Prop::ReportsImageLoad(_)
			| Prop::ImageCachePolicy(_)
			| Prop::AutoMirrored(_)
			| Prop::AccessibilityLabel(_)
			| Prop::AccessibilityRole(_)
			| Prop::Checked(_)
			| Prop::Selected(_)
			| Prop::Expanded(_)
			| Prop::Disabled(_)
			| Prop::ValueRange(_)
			| Prop::StateDescription(_)
			| Prop::SelectableGroup(_)
			| Prop::Adjustable(_)
			| Prop::LiveRegion(_)
			| Prop::PaneTitle(_)
			| Prop::CustomActions(_)
			| Prop::RoleDescription(_)
			| Prop::MergeDescendants(_)
			| Prop::TraversalBefore(_)
			| Prop::TraversalAfter(_)
			| Prop::CollectionInfo(_)
			| Prop::CollectionItemInfo(_)
			| Prop::ListOverscroll(_)
			| Prop::ListNestedScrolling(_)
			| Prop::ListSnap(_)
			| Prop::ListScrollStateReported(_)
			| Prop::ListRefreshValues(_)
			| Prop::ListRefreshIndicator(_)
			| Prop::ListFollowsEnd(_)
			| Prop::OverlayTrapsFocus(_)
			| Prop::AnchorOffsetAlong(_)
			| Prop::AnchorOffsetAway(_)
			| Prop::OverlayZIndex(_)
			| Prop::Dismissable(_)
			| Prop::AccessibilityError(_)
			| Prop::AccessibilityHidden(_)
			| Prop::HintColor(_)
			| Prop::AutofillHints(_)
			| Prop::ClickableRanges(_)
			| Prop::LongPressRanges(_)
			| Prop::Selectable(_)
			| Prop::SelectionActions(_)
			| Prop::TestTag(_)
			| Prop::InputMask(_)
			| Prop::InlineAt(_)
			| Prop::DebugName(_)
			| Prop::ScrollbarColor(_)
			| Prop::ClickLabel(_)
			| Prop::LongPressLabel(_)
			| Prop::KeyboardFlags(_)
			| Prop::AndroidInputTypeFlags(_)
			| Prop::AndroidImeFlags(_)
			| Prop::MaxLength(_)
			| Prop::AllowedCharacters(_)
			| Prop::ReceivedContentTypes(_)
			| Prop::TextInputCustomizers(_)
			| Prop::NativeViewKey(_)
			| Prop::ReportsLayout(_)
			| Prop::ReportsLayoutInWindow(_)
			| Prop::ReportsTextLayout(_)
			| Prop::ReportsScrollLayout(_)
			| Prop::ReportsSelectionLayout(_)
			| Prop::TrackedFrame(_)
			| Prop::FrameLengths(_)
			| Prop::DisplayList(_)
	};
}
use non_layout_props;

fn display(display: wire::Display) -> Display {
	match display {
		wire::Display::Block => Display::Block,
		wire::Display::Flex => Display::Flex,
		wire::Display::None => Display::None,
		wire::Display::Grid => Display::Grid,
	}
}

#[inline]
fn grid_line(line: Line<wire::GridPlacement>) -> Line<GridPlacement<String>> {
	Line {
		start: grid_placement(line.start),
		end: grid_placement(line.end),
	}
}

#[inline]
fn grid_placement(placement: wire::GridPlacement) -> GridPlacement<String> {
	match placement {
		wire::GridPlacement::Auto => GridPlacement::Auto,
		wire::GridPlacement::Line(line) => GridPlacement::from_line_index(line),
		wire::GridPlacement::Span(span) => GridPlacement::from_span(span),
	}
}

fn flex_direction(direction: wire::FlexDirection) -> FlexDirection {
	match direction {
		wire::FlexDirection::Row => FlexDirection::Row,
		wire::FlexDirection::Column => FlexDirection::Column,
		wire::FlexDirection::RowReverse => FlexDirection::RowReverse,
		wire::FlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
	}
}

fn flex_wrap(wrap: wire::FlexWrap) -> FlexWrap {
	match wrap {
		wire::FlexWrap::NoWrap => FlexWrap::NoWrap,
		wire::FlexWrap::Wrap => FlexWrap::Wrap,
		wire::FlexWrap::WrapReverse => FlexWrap::WrapReverse,
	}
}

fn position(position: wire::Position) -> Position {
	match position {
		wire::Position::Relative => Position::Relative,
		wire::Position::Absolute => Position::Absolute,
	}
}

fn overflow(overflow: wire::Overflow) -> Overflow {
	match overflow {
		wire::Overflow::Visible => Overflow::Visible,
		wire::Overflow::Clip => Overflow::Clip,
		wire::Overflow::Hidden => Overflow::Hidden,
	}
}

fn dimension(length: Length, density: f32) -> Dimension {
	length_percentage_auto(length, density).into()
}

fn length_percentage_auto(length: Length, density: f32) -> LengthPercentageAuto {
	match length {
		Length::Auto => LengthPercentageAuto::auto(),
		Length::Dp(dp) => LengthPercentageAuto::length(dp * density),
		Length::Fraction(fraction) => LengthPercentageAuto::percent(fraction),
	}
}

fn length_percentage(length: DefiniteLength, density: f32) -> LengthPercentage {
	match length {
		DefiniteLength::Dp(dp) => pixels(dp, density),
		DefiniteLength::Fraction(fraction) => LengthPercentage::percent(fraction),
	}
}

fn pixels(dp: f32, density: f32) -> LengthPercentage {
	LengthPercentage::length(dp * density)
}

fn align_items(align: wire::AlignItems) -> AlignItems {
	match align {
		wire::AlignItems::Start => AlignItems::START,
		wire::AlignItems::End => AlignItems::END,
		wire::AlignItems::FlexStart => AlignItems::FLEX_START,
		wire::AlignItems::FlexEnd => AlignItems::FLEX_END,
		wire::AlignItems::Center => AlignItems::CENTER,
		wire::AlignItems::Baseline => AlignItems::BASELINE,
		wire::AlignItems::Stretch => AlignItems::STRETCH,
	}
}

fn align_content(align: wire::AlignContent) -> AlignContent {
	match align {
		wire::AlignContent::Start => AlignContent::START,
		wire::AlignContent::End => AlignContent::END,
		wire::AlignContent::FlexStart => AlignContent::FLEX_START,
		wire::AlignContent::FlexEnd => AlignContent::FLEX_END,
		wire::AlignContent::Center => AlignContent::CENTER,
		wire::AlignContent::Stretch => AlignContent::STRETCH,
		wire::AlignContent::SpaceBetween => AlignContent::SPACE_BETWEEN,
		wire::AlignContent::SpaceEvenly => AlignContent::SPACE_EVENLY,
		wire::AlignContent::SpaceAround => AlignContent::SPACE_AROUND,
	}
}

#[cfg(test)]
mod tests {
	use gpui_android_wire::PropId;

	use super::{Effect, LayoutStyle, StreamProp, apply, classify};

	#[test]
	fn layout_style_is_copy_and_matches_wire_defaults() {
		fn assert_copy<T: Copy>() {}
		assert_copy::<LayoutStyle>();

		let mut from_props = LayoutStyle::DEFAULT;
		for prop in PropId::ALL {
			let effect = apply(&mut from_props, prop.default_value(), 2.75);
			match classify(*prop) {
				StreamProp::DecodeStyle => assert_eq!(effect, Effect::Style, "{prop:?}"),
				StreamProp::SkipContent => assert_eq!(effect, Effect::Content, "{prop:?}"),
				StreamProp::SkipImage => assert_eq!(effect, Effect::Image, "{prop:?}"),
				StreamProp::Decode | StreamProp::Skip => {
					assert_ne!(effect, Effect::Style, "{prop:?}");
					assert_ne!(effect, Effect::Content, "{prop:?}");
					assert_ne!(effect, Effect::Image, "{prop:?}");
				}
			}
		}
		assert_eq!(from_props, LayoutStyle::DEFAULT);
	}
}
