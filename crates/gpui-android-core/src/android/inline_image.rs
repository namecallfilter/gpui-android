use std::iter;
use std::ops::Range;

use gpui_android_wire::{self as wire, InlineAlignment};

use super::image_layer::Picture;
use super::{ImageLayer, InlineElement, SelectionConfig, TextMetrics, TextWithElements};
use crate::element::seal::Sealed;
use crate::listeners::ElementListener;
use crate::node_props::rgba;
use crate::{App, Hsla, ImageSource, Pixels, SharedUri, Size, StyledText, Window};

/// An image that a text shows in the place of a part of it, such as an icon, an emoji or an avatar.
/// That part of the text is what is selected, copied and read out.
///
/// Each [`layer`](Self::layer) is an image over it. What changes a layer sends the text's runs again,
/// lays the text out again and ends a selection in it, so for images that change often in a long
/// text, or that are to be pressed on their own, an [`InlineElement`] costs less.
///
/// # Examples
///
/// A status dot on an avatar, and a badge that hangs over the corner of an icon and moves the text
/// around it out of its way:
///
/// ```
/// use gpui::android::{ImageLayer, InlineImage, StyledTextExt};
/// use gpui::{Anchor, SharedUri, StyledText, point, px, size};
///
/// let asset = |name: &str| SharedUri::from(format!("file:///android_asset/{name}.png"));
/// let dot = ImageLayer::new(asset("online"), size(px(8.), px(8.))).anchor(Anchor::BottomRight);
/// let avatar = InlineImage::new(asset("ada"), size(px(24.), px(24.))).layer(dot);
/// let badge = ImageLayer::new(asset("badge"), size(px(10.), px(10.)))
/// 	.anchor(Anchor::TopRight)
/// 	.offset(point(px(3.), px(-3.)));
/// let bell = InlineImage::new(asset("bell"), size(px(20.), px(20.)))
/// 	.layer(badge)
/// 	.fit_layers();
/// let line =
/// 	StyledText::new("@ada has 2 alerts").with_inline_images([(0..4, avatar), (9..10, bell)]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct InlineImage {
	picture: Picture,
	font_scaled: bool,
	overlay: bool,
	alignment: InlineAlignment,
	layers: Vec<ImageLayer>,
	fits_layers: bool,
}

impl InlineImage {
	/// An image that is loaded from `source`, as [`img`](crate::img) loads one, and takes `size`
	/// on its line.
	///
	/// # Panics
	///
	/// Panics if a side of `size` is negative or not finite.
	#[must_use]
	pub fn new(source: impl Into<ImageSource>, size: Size<Pixels>) -> Self {
		Self::of(Picture::new(source.into(), Some(size.width), size.height))
	}

	/// An image that is loaded from `source` and is `height` high on its line, and as wide as the
	/// ratio of the loaded image makes it there, for images whose ratios the app does not know. It
	/// takes no room until it is loaded, and then its text is laid out again.
	///
	/// # Panics
	///
	/// Panics if `height` is negative or not finite.
	#[must_use]
	pub fn with_height(source: impl Into<ImageSource>, height: Pixels) -> Self {
		Self::of(Picture::new(source.into(), None, height))
	}

	fn of(picture: Picture) -> Self {
		Self {
			picture,
			font_scaled: false,
			overlay: false,
			alignment: InlineAlignment::Center,
			layers: Vec::new(),
			fits_layers: false,
		}
	}

	/// Has the image follow the system font scale as a text whose size is the image's height does,
	/// which makes that a height in Android's scaled pixels, as an `sp` placeholder of Compose's
	/// `InlineTextContent` has. Its width, its layers and their offsets grow by as much as the height
	/// does, so the image keeps its shape.
	#[must_use]
	pub fn scale_with_font(mut self) -> Self {
		self.font_scaled = true;
		self
	}

	/// Draws `color` behind the image, over all of its size.
	#[must_use]
	pub fn background(mut self, color: impl Into<Hsla>) -> Self {
		self.picture.background = Some(color.into());
		self
	}

	/// Draws `layer` over the image and the layers that it has.
	///
	/// A layer that is larger than the image, or hangs over its edge, takes no room of its own unless
	/// the image [fits its layers](Self::fit_layers): it is drawn over the text beside it. A text that
	/// is [cut](crate::Styled::truncate) or [clamped](crate::Styled::line_clamp) clips what reaches past
	/// the text's own edges.
	///
	/// The layers of an image that has [no width](Self::with_height) until it is loaded are drawn once
	/// it is, unless the image fits them.
	#[must_use]
	pub fn layer(mut self, layer: ImageLayer) -> Self {
		self.layers.push(layer);
		self
	}

	/// Has the image take the room of the box around it and all of its layers, where they are drawn,
	/// and not only its own. [`align`](Self::align) puts that box on its line.
	#[must_use]
	pub fn fit_layers(mut self) -> Self {
		self.fits_layers = true;
		self
	}

	/// Draws the image over the inline image that its range follows, with their middles together, and
	/// has it take no room on its line. Overlays that follow each other are drawn over the same image,
	/// the last on top, and over its layers. An overlay whose range does not start where another inline
	/// image's ends takes its room as an image that is not one does.
	///
	/// Give the image that is under it a [`layer`](Self::layer) in its place, and that image the ranges
	/// of both: `[(0..5, under), (5..9, over.overlay())]` is `[(0..9, under.layer(over))]`, where `over`
	/// is an [`ImageLayer`].
	#[deprecated(note = "give the image under it an `ImageLayer` with `InlineImage::layer`")]
	#[must_use]
	pub fn overlay(mut self) -> Self {
		self.overlay = true;
		self
	}

	/// Puts the image at `alignment` on its line, which is in its middle unless this says
	/// otherwise.
	#[must_use]
	pub fn align(mut self, alignment: InlineAlignment) -> Self {
		self.alignment = alignment;
		self
	}

	/// An image that draws nothing and takes `size` on its line at `alignment`.
	pub(crate) fn placeholder(size: Size<Pixels>, alignment: InlineAlignment) -> Self {
		Self::new(SharedUri::default(), size).align(alignment)
	}

	/// Where the image and then each of its layers is loaded from.
	pub(crate) fn sources(&self) -> impl Iterator<Item = &ImageSource> {
		let layers = self.layers.iter().map(|layer| &layer.picture.source);
		iter::once(&self.picture.source).chain(layers)
	}

	/// The layers as a run sends them, each loaded from the next of `sources`.
	pub(crate) fn layers_to_wire<'source>(
		&self, sources: impl Iterator<Item = &'source str>,
	) -> wire::ImageLayersBuf {
		let mut layers = wire::ImageLayersBuf::default();
		for (layer, source) in self.layers.iter().zip(sources) {
			layers.push(&layer.to_wire(source));
		}
		layers
	}

	/// The image as a run sends it, loaded from `source`, under `layers`.
	pub(crate) fn to_wire<'text>(
		&self, source: &'text str, layers: &'text wire::ImageLayersBuf,
	) -> wire::InlineImage<'text> {
		wire::InlineImage {
			source,
			width: self.picture.width.map(f32::from),
			height: self.picture.height.into(),
			font_scaled: self.font_scaled,
			background: self.picture.background.map(rgba),
			overlay: self.overlay,
			alignment: self.alignment,
			stack: (!self.layers.is_empty()).then(|| wire::ImageStack {
				layers: layers.as_records(),
				fitted: self.fits_layers,
			}),
		}
	}
}

/// What this engine adds to [`StyledText`].
///
/// # Examples
///
/// ```
/// use gpui::android::{InlineImage, StyledTextExt};
/// use gpui::{SharedUri, StyledText, px, size};
///
/// let wave = InlineImage::new(
/// 	SharedUri::from("file:///android_asset/wave.png"),
/// 	size(px(20.), px(20.)),
/// );
/// let line = StyledText::new("Hello :wave:").with_inline_images([(6..12, wave)]);
/// ```
pub trait StyledTextExt: Sealed {
	/// Shows each of `images` in the place of the range of bytes of the text that it comes with.
	/// The ranges are in the order they are in the text, and no two of them overlap.
	///
	/// An image takes the place of all of its range as one piece, which a line neither breaks nor
	/// cuts with its ellipsis. A run or a highlight that covers a part of the range styles only the
	/// text around it: the image is drawn with no color, background, underline or strikethrough
	/// but its own. The text of the range is what an accessibility service reads in the image's
	/// place.
	///
	/// The image is as wide and as high on its line as its size, in pixels that do not follow the
	/// system font scale unless it [scales with the font](InlineImage::scale_with_font), or as the
	/// box around it and its layers if it [fits them](InlineImage::fit_layers). It is
	/// drawn as large as fits in its size, keeping its ratio, with its middle at the middle of
	/// the line unless it is [aligned](InlineImage::align) otherwise. A line is as high as the
	/// highest image on it where that is higher than its line height, and its text stays in its
	/// middle. The text is laid out before any image is loaded,
	/// so loading one changes nothing but what is drawn, unless the image, or a layer that it fits, is
	/// [as wide as its ratio makes it](InlineImage::with_height): nothing is drawn in an image's
	/// place until its image is loaded, and nothing if it cannot be. An SVG image is drawn at the
	/// size it takes on its line.
	///
	/// # Panics
	///
	/// Panics if a range is empty, starts before the one before it ends, ends past the text, or
	/// starts or ends between the bytes of a character.
	#[must_use]
	fn with_inline_images(
		self, images: impl IntoIterator<Item = (Range<usize>, InlineImage)>,
	) -> Self;

	/// Shows each of `elements` in the place of the range of bytes of the text that it comes
	/// with, as Compose's `InlineTextContent` does. No two of the ranges, nor one of them and an
	/// inline image of the text, overlap.
	///
	/// An element takes the place of its range as an inline image of its size does, and is laid
	/// out in a box of that size. The returned element is a div that holds the text and the
	/// boxes, and the host moves each box to where the text draws its range once the div is laid
	/// out: the layout itself, and so a frame that follows a box's, puts the box under the text.
	/// A box is not drawn while a line clamp or an ellipsis cuts the text before its range. The
	/// text of the range is what an accessibility service reads in the element's place, and the
	/// element is read on its own.
	///
	/// # Examples
	///
	/// ```
	/// use gpui::android::{InlineElement, StyledTextExt};
	/// use gpui::{ParentElement, StyledText, div, px, size};
	///
	/// let badge = InlineElement::new(div().child("new"), size(px(40.), px(20.)));
	/// let line = StyledText::new("A [new] feature").with_inline_elements([(2..7, badge)]);
	/// ```
	///
	/// # Panics
	///
	/// Panics if a range is empty, overlaps another or one of the text's inline images, ends
	/// past the text, or starts or ends between the bytes of a character.
	#[must_use]
	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements;

	/// Lets a long press on the text select the word under the finger, as Android's selectable
	/// text does. A handle at each end of the selection moves that end, and Android's floating
	/// menu over it copies the selection to the clipboard, shares it or selects all of the text.
	/// A tap on the text, a copy, a share or a change of the text ends the selection. A selection
	/// is of one text, and an inline image is copied as the text of its range.
	///
	/// A selectable text takes every touch that comes down on it, so a tap on it clicks no element
	/// around it, but a finger that moves still scrolls the page it is in.
	#[must_use]
	fn selectable(self) -> Self;

	/// Makes the text [selectable](Self::selectable), with the actions of `config` in its
	/// selection menu after Android's own.
	#[must_use]
	fn selection(self, config: SelectionConfig) -> Self;

	/// Calls `listener` with how the host laid the text out: once after each render that changes the
	/// text or how it is laid out, even if the [`TextMetrics`] come out the same, and then whenever
	/// they change, as they do when the text is given another width or an image in it is loaded. A
	/// later call replaces the listener of an earlier one.
	///
	/// The host lays a text out after the app rendered it, so a change that the listener makes is
	/// shown a frame later.
	///
	/// # Examples
	///
	/// A "Show more" that only a text that is cut has:
	///
	/// ```
	/// use gpui::android::{StyledTextExt, TextMetrics};
	/// use gpui::prelude::*;
	/// use gpui::{SharedString, StyledText, Window, div};
	///
	/// struct Post {
	/// 	body: SharedString,
	/// 	expanded: bool,
	/// 	cut: bool,
	/// }
	///
	/// impl Render for Post {
	/// 	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
	/// 		let laid_out = cx.listener(|post, metrics: &TextMetrics, _, cx| {
	/// 			if !post.expanded && post.cut != metrics.truncated {
	/// 				post.cut = metrics.truncated;
	/// 				cx.notify();
	/// 			}
	/// 		});
	/// 		let expand = cx.listener(|post, _, _, cx| {
	/// 			post.expanded = true;
	/// 			cx.notify();
	/// 		});
	/// 		let body = StyledText::new(self.body.clone()).on_text_layout(laid_out);
	/// 		div()
	/// 			.child(
	/// 				div()
	/// 					.when(!self.expanded, |text| text.line_clamp(3).text_ellipsis())
	/// 					.child(body),
	/// 			)
	/// 			.when(self.cut && !self.expanded, |post| {
	/// 				post.child(div().id("more").on_click(expand).child("Show more"))
	/// 			})
	/// 	}
	/// }
	/// ```
	#[must_use]
	fn on_text_layout(
		self, listener: impl Fn(&TextMetrics, &mut Window, &mut App) + 'static,
	) -> Self;
}

impl StyledTextExt for StyledText {
	fn with_inline_images(
		self, images: impl IntoIterator<Item = (Range<usize>, InlineImage)>,
	) -> Self {
		self.with_images(images.into_iter().collect())
	}

	fn with_inline_elements(
		self, elements: impl IntoIterator<Item = (Range<usize>, InlineElement)>,
	) -> TextWithElements {
		TextWithElements::new(self, elements.into_iter().collect())
	}

	fn selectable(mut self) -> Self {
		self.selectable = true;
		self
	}

	fn selection(self, config: SelectionConfig) -> Self {
		self.with_selection(config)
	}

	fn on_text_layout(
		self, listener: impl Fn(&TextMetrics, &mut Window, &mut App) + 'static,
	) -> Self {
		self.with_layout_listener(ElementListener::new(listener))
	}
}
