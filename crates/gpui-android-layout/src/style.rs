use gpui_android_wire::{self as wire, DefiniteLength, Length, Prop, Sides};
use taffy::style_helpers::{TaffyGridLine, TaffyGridSpan, evenly_sized_tracks};
use taffy::{
	AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, GridPlacement,
	GridTemplateComponent, LengthPercentage, LengthPercentageAuto, Overflow, Position, Style,
};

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
}

/// Sets `prop` in `style` if it is a layout prop, and says which kind of prop it is.
///
/// Lengths in dp become pixels at `density` pixels to the dp.
#[expect(clippy::too_many_lines, reason = "one short arm for each prop")]
pub(crate) fn apply(style: &mut Style, prop: Prop<'_>, density: f32) -> Effect {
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
		Prop::GridColumns(count) => style.grid_template_columns = tracks(count),
		Prop::GridRows(count) => style.grid_template_rows = tracks(count),
		Prop::GridColumnStart(start) => style.grid_column.start = grid_placement(start),
		Prop::GridColumnEnd(end) => style.grid_column.end = grid_placement(end),
		Prop::GridRowStart(start) => style.grid_row.start = grid_placement(start),
		Prop::GridRowEnd(end) => style.grid_row.end = grid_placement(end),
		Prop::Text(_)
		| Prop::TextSize(_)
		| Prop::FontWeight(_)
		| Prop::FontItalic(_)
		| Prop::FontFamily(_)
		| Prop::LineHeight(_)
		| Prop::LetterSpacing(_)
		| Prop::TextWrap(_)
		| Prop::TextEllipsis(_)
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
		Prop::Background(_)
		| Prop::BackgroundGradient(_)
		| Prop::ClipShape(_)
		| Prop::TextColor(_)
		| Prop::Clickable(_)
		| Prop::Ripple(_)
		| Prop::OverlayModal(_)
		| Prop::AnchorSide(_)
		| Prop::AnchorAlign(_)
		| Prop::OverlayOrder(_)
		| Prop::OverlayEdgeMarginX(_)
		| Prop::OverlayEdgeMarginY(_)
		| Prop::PointerEvents(_)
		| Prop::ListAlignment(_)
		| Prop::RowHeightEstimate(_)
		| Prop::ListLanes(_)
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
		| Prop::Underline(_)
		| Prop::Strikethrough(_)
		| Prop::TextBackground(_)
		| Prop::ObjectFit(_)
		| Prop::Grayscale(_)
		| Prop::ImageSourceRect(_)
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
		| Prop::Dismissable(_)
		| Prop::AccessibilityError(_)
		| Prop::AccessibilityHidden(_)
		| Prop::HintColor(_)
		| Prop::AutofillHints(_)
		| Prop::ClickableRanges(_)
		| Prop::LongPressRanges(_)
		| Prop::Selectable(_)
		| Prop::TestTag(_)
		| Prop::InputMask(_)
		| Prop::InlineAt(_)
		| Prop::DebugName(_)
		| Prop::ScrollbarColor(_)
		| Prop::ClickLabel(_)
		| Prop::LongPressLabel(_)
		| Prop::NativeViewKey(_)
		| Prop::ReportsLayout(_)
		| Prop::ReportsLayoutInWindow(_)
		| Prop::TrackedFrame(_)
		| Prop::FrameLengths(_)
		| Prop::DisplayList(_) => return Effect::None,
	}
	Effect::Style
}

fn display(display: wire::Display) -> Display {
	match display {
		wire::Display::Block => Display::Block,
		wire::Display::Flex => Display::Flex,
		wire::Display::None => Display::None,
		wire::Display::Grid => Display::Grid,
	}
}

fn tracks(count: Option<u16>) -> Vec<GridTemplateComponent<String>> {
	count.map_or_default(evenly_sized_tracks)
}

fn grid_placement(placement: wire::GridPlacement) -> GridPlacement {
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
