// Adapted from gpui 0.3.0, `src/element.rs`, and `src/view.rs` for `ViewElement`.

//! Elements describe what a view shows. They are built by [`Render::render`] on every render and
//! are only descriptions: the engine compares them with the tree of native views it keeps and
//! sends the host the difference.

use std::fmt::{self, Debug, Formatter};
use std::iter;
use std::ops::Range;

use gpui_android_wire::NodeKind;

use crate::android::{DrivenPaint, ListLayout, LiveText, Overlay, TextInput};
use crate::elements::{RenderAnimation, SvgFit, SvgSource};
use crate::node_props::NativeViewProps;
use crate::util::FluentBuilder;
use crate::{
	AnyView, App, Bounds, Context, ElementId, ImageSource, ImageStyle, InteractiveText,
	Interactivity, ListState, Overflow, Pixels, Styled, StyledText, UniformListScrollHandle,
	Window, div,
};

pub(crate) mod seal {
	/// Restricts implementations of [`Element`](super::Element) and of
	/// [`StyledTextExt`](crate::android::StyledTextExt) to this crate.
	pub trait Sealed {}
}

/// Implemented by the types that describe one node of a window's contents.
///
/// GPUI's elements lay themselves out and paint. Here the host does both with native views, so
/// this trait has no layout or paint methods and cannot be implemented outside this crate.
pub trait Element: 'static + Sized + seal::Sealed {
	/// Convert this element into a dynamically-typed [`AnyElement`].
	fn into_any(self) -> AnyElement;
}

impl<T: Element> IntoElement for T {
	type Element = Self;

	fn into_element(self) -> Self::Element {
		self
	}
}

/// Implemented by any type that can be converted into an element.
pub trait IntoElement: Sized {
	/// The specific type of element into which the implementing type is converted.
	/// Useful for converting other types into elements automatically, like Strings.
	type Element: Element;

	/// Convert self into a type that implements [`Element`].
	fn into_element(self) -> Self::Element;

	/// Convert self into a dynamically-typed [`AnyElement`].
	fn into_any_element(self) -> AnyElement {
		self.into_element().into_any()
	}
}

impl<T: IntoElement> FluentBuilder for T {}

/// An object that can be drawn to the screen. This is the trait that distinguishes "views" from
/// other entities. Views are `Entity`'s which `impl Render` and drawn to the screen.
pub trait Render: 'static + Sized {
	/// Render this view into an element tree.
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement;
}

/// You can derive [`IntoElement`] on any type that implements this trait.
/// It is used to construct reusable `components` out of plain data. Think of
/// components as a recipe for a certain pattern of elements. `RenderOnce` allows
/// you to invoke this pattern, without breaking the fluent builder pattern of
/// the element APIs.
pub trait RenderOnce: 'static {
	/// Render this component into an element tree. Note that this method
	/// takes ownership of self, as compared to [`Render::render()`] method
	/// which takes a mutable reference.
	fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement;
}

/// This is a helper trait to provide a uniform interface for constructing elements that
/// can accept any number of any kind of child elements.
pub trait ParentElement {
	/// Extend this element's children with the given child elements.
	fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>);

	/// Add a single child element to this element.
	#[must_use]
	fn child(mut self, child: impl IntoElement) -> Self
	where
		Self: Sized,
	{
		self.extend(iter::once(child.into_any_element()));
		self
	}

	/// Add multiple child elements to this element.
	#[must_use]
	fn children(mut self, children: impl IntoIterator<Item = impl IntoElement>) -> Self
	where
		Self: Sized,
	{
		self.extend(children.into_iter().map(IntoElement::into_any_element));
		self
	}
}

/// A dynamically typed element that can be used to store any element type.
#[derive(Debug)]
pub struct AnyElement(pub(crate) ElementKind);

#[derive(Debug)]
pub(crate) enum ElementKind {
	Node(NodeElement),
	/// Stands for the element its function returns, which takes the component's place in the
	/// tree.
	Component(RenderComponent),
	/// Stands for the element the view renders, which takes the view's place in the tree.
	View(AnyView),
	/// Stands for the element that the animation renders, which takes its place in the tree.
	Animation(RenderAnimation),
}

/// An element that is shown by a node of its own.
#[derive(Debug)]
pub(crate) enum NodeElement {
	Div {
		interactivity: Interactivity,
		children: Vec<AnyElement>,
		/// Where the host draws the div in the text of its parent's first child, as the
		/// `InlineAt` prop says.
		inline_at: Option<u32>,
	},
	Text(StyledText),
	InteractiveText(Box<InteractiveText>),
	/// A text whose node shows the live text's text as it changes.
	LiveText(LiveText),
	/// A list of rows. `render` renders those of them that the host asks for.
	List(Box<ListNodeElement>),
	Img(Box<ImgNodeElement>),
	Svg(Box<SvgNodeElement>),
	TextInput(Box<TextInput>),
	/// A view that the factory the app registered as `view.name` makes on the host, which the host
	/// gives the JSON object `view.arguments`.
	NativeView(Box<NativeViewNodeElement>),
	/// An overlay, whose children the host shows in a layer above the window's content.
	Overlay(Box<Overlay>),
	/// A canvas, which `paint` draws once its size is known.
	Canvas(Box<CanvasNodeElement>),
}

#[derive(Debug)]
pub(crate) struct CanvasNodeElement {
	pub(crate) interactivity: Interactivity,
	pub(crate) paint: PaintCanvas,
}

#[derive(Debug)]
pub(crate) struct ListNodeElement {
	pub(crate) interactivity: Interactivity,
	pub(crate) rows: RowCount,
	pub(crate) render: RenderRows,
	pub(crate) layout: ListLayout,
}

#[derive(Debug)]
pub(crate) struct ImgNodeElement {
	pub(crate) interactivity: Interactivity,
	pub(crate) source: ImageSource,
	pub(crate) style: ImageStyle,
}

#[derive(Debug)]
pub(crate) struct SvgNodeElement {
	pub(crate) interactivity: Interactivity,
	pub(crate) source: Option<SvgSource>,
	pub(crate) fit: SvgFit,
}

#[derive(Debug)]
pub(crate) struct NativeViewNodeElement {
	pub(crate) interactivity: Interactivity,
	pub(crate) view: NativeViewProps,
}

/// How many rows a list has.
#[derive(Debug)]
pub(crate) enum RowCount {
	/// As many as the element says. The rows it gains or loses when it says another number are
	/// its last. The handle, if the element tracks one, says where the list is asked to scroll
	/// to.
	Fixed {
		count: usize,
		handle: Option<UniformListScrollHandle>,
	},
	/// As many as the state has, which says where rows come and go.
	Tracked(ListState),
}

/// Rows replaced by other rows: `removed` rows from the row `start` on by `inserted` new ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Splice {
	pub(crate) start: u32,
	pub(crate) removed: u32,
	pub(crate) inserted: u32,
}

/// A change to which rows a list has, or to their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowChange {
	Splice(Splice),
	/// The row `from` moves to `to`, and the rows between them one place toward `from`.
	Move {
		from: u32,
		to: u32,
	},
}

impl RowChange {
	/// The splices that leave each row where this change does, by number: a move is the splice
	/// that removes its row and then the one that inserts a row at `to`.
	pub(crate) fn splices(self) -> impl Iterator<Item = Splice> {
		let (first, then) = match self {
			Self::Splice(splice) => (splice, None),
			Self::Move { from, to } => {
				let removed = Splice {
					start: from,
					removed: 1,
					inserted: 0,
				};
				let inserted = Splice {
					start: to,
					removed: 0,
					inserted: 1,
				};
				(removed, Some(inserted))
			}
		};
		iter::once(first).chain(then)
	}
}

/// How many rows a list of `items` items has.
///
/// # Panics
///
/// Panics if that is more than `i32::MAX`.
pub(crate) fn row_count(items: usize) -> u32 {
	// A host counts the rows of a list in an `i32`.
	let rows = i32::try_from(items).expect("a list has at most `i32::MAX` rows");
	rows.cast_unsigned()
}

pub(crate) fn index(number: u32) -> usize {
	usize::try_from(number).expect("a `u32` fits in `usize` on every supported target")
}

impl NodeElement {
	/// A div that scrolls both ways is shown by a node that scrolls up and down, because no
	/// Android view scrolls both ways.
	pub(crate) fn kind(&self) -> NodeKind {
		match self {
			Self::Div { interactivity, .. } => {
				if let Some(style) = interactivity.base_style.as_deref() {
					if style.overflow.y == Some(Overflow::Scroll) {
						return NodeKind::ScrollY;
					}
					if style.overflow.x == Some(Overflow::Scroll) {
						return NodeKind::ScrollX;
					}
				}
				NodeKind::Container
			}
			Self::Text(_) | Self::InteractiveText(_) | Self::LiveText(_) => NodeKind::Text,
			Self::List(_) => NodeKind::List,
			Self::Img(_) => NodeKind::Image,
			Self::Svg(_) => NodeKind::Svg,
			Self::TextInput(_) => NodeKind::TextInput,
			Self::NativeView(_) => NodeKind::NativeView,
			Self::Overlay(_) => NodeKind::Overlay,
			Self::Canvas(_) => NodeKind::Canvas,
		}
	}

	pub(crate) fn id(&self) -> Option<&ElementId> {
		match self {
			Self::Div { interactivity, .. } => interactivity.element_id.as_ref(),
			Self::Canvas(canvas) => canvas.interactivity.element_id.as_ref(),
			Self::List(list) => list.interactivity.element_id.as_ref(),
			Self::Img(img) => img.interactivity.element_id.as_ref(),
			Self::Svg(svg) => svg.interactivity.element_id.as_ref(),
			Self::NativeView(native) => native.interactivity.element_id.as_ref(),
			Self::TextInput(input) => input.interactivity.element_id.as_ref(),
			Self::Overlay(overlay) => overlay.interactivity.element_id.as_ref(),
			Self::InteractiveText(text) => Some(text.id()),
			Self::Text(_) | Self::LiveText(_) => None,
		}
	}

	/// The key of a native view, which is empty for none and for an element of another kind.
	pub(crate) fn native_view_key(&self) -> &str {
		match self {
			Self::NativeView(native) => &native.view.key,
			_ => "",
		}
	}
}

/// Renders the rows of a list.
pub(crate) struct RenderRows(Box<RenderRowsFn>);

type RenderRowsFn = dyn FnMut(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement>;

impl RenderRows {
	pub(crate) fn new(
		render: impl FnMut(Range<usize>, &mut Window, &mut App) -> Vec<AnyElement> + 'static,
	) -> Self {
		Self(Box::new(render))
	}

	/// The elements of the rows in `rows`, first row first.
	///
	/// # Panics
	///
	/// Panics if the app's function does not return one element for each row.
	pub(crate) fn render(
		&mut self, rows: Range<usize>, window: &mut Window, cx: &mut App,
	) -> Vec<AnyElement> {
		let asked_for = rows.len();
		let elements = (self.0)(rows, window, cx);
		assert_eq!(
			elements.len(),
			asked_for,
			"the function given to a list returns one element for each item it is asked for"
		);
		elements
	}
}

impl Debug for RenderRows {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RenderRows").finish_non_exhaustive()
	}
}

/// What draws a canvas in the bounds it is given.
pub(crate) enum PaintCanvas {
	/// A closure that draws once, at the canvas's size.
	Once(Box<PaintCanvasFn>),
	/// A closure that draws each end of each interval between the stops of a driven value.
	Driven(DrivenPaint),
}

type PaintCanvasFn = dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App);

impl Debug for PaintCanvas {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("PaintCanvas").finish_non_exhaustive()
	}
}

pub(crate) struct RenderComponent(Box<RenderFn>);

type RenderFn = dyn FnOnce(&mut Window, &mut App) -> AnyElement;

impl RenderComponent {
	pub(crate) fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
		(self.0)(window, cx)
	}
}

impl Debug for RenderComponent {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("RenderComponent").finish_non_exhaustive()
	}
}

impl seal::Sealed for AnyElement {}

impl Element for AnyElement {
	fn into_any(self) -> AnyElement {
		self
	}
}

/// An element for rendering components. An implementation detail of the [`IntoElement`] derive
/// macro for [`RenderOnce`].
#[doc(hidden)]
#[derive(Debug)]
pub struct ViewElement<V: RenderOnce> {
	view: V,
}

impl<V: RenderOnce> ViewElement<V> {
	/// Wraps a component as an element.
	pub fn new(view: V) -> Self {
		Self { view }
	}
}

impl<V: RenderOnce> seal::Sealed for ViewElement<V> {}

impl<V: RenderOnce> Element for ViewElement<V> {
	fn into_any(self) -> AnyElement {
		let render =
			|window: &mut Window, cx: &mut App| self.view.render(window, cx).into_any_element();
		AnyElement(ElementKind::Component(RenderComponent(Box::new(render))))
	}
}

/// The empty element, which renders nothing and takes no room in layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Empty;

impl seal::Sealed for Empty {}

impl Element for Empty {
	fn into_any(self) -> AnyElement {
		div().hidden().into_any()
	}
}

impl Render for Empty {
	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
		Empty
	}
}

#[cfg(test)]
mod tests {
	use std::mem::size_of;

	use super::*;
	use crate::Div;

	#[test]
	fn any_element_and_div_stay_compact() {
		assert!(
			size_of::<Interactivity>() <= 64,
			"Interactivity grew to {} bytes; keep cold fields boxed",
			size_of::<Interactivity>()
		);
		assert!(
			size_of::<Div>() <= 80,
			"Div grew to {} bytes",
			size_of::<Div>()
		);
		assert!(
			size_of::<AnyElement>() <= 96,
			"AnyElement grew to {} bytes; box cold NodeElement variants",
			size_of::<AnyElement>()
		);
	}
}
