// `StyledText` is adapted from gpui 0.3.0, `src/elements/text.rs`. The rest is written for this
// engine.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::mem;
use std::ops::Range;
use std::rc::Rc;

use crate::android::{ChosenAction, InlineImage, SelectionConfig, TextMetrics};
use crate::element::seal::Sealed;
use crate::element::{ElementKind, NodeElement};
use crate::listeners::ElementListener;
use crate::{
	AnyElement, App, Element, ElementId, HighlightStyle, IntoElement, SharedString, TextLayout,
	TextRun, TextStyle, Window,
};

type InlineImages = Vec<(Range<usize>, InlineImage)>;

impl Sealed for &'static str {}

impl Element for &'static str {
	fn into_any(self) -> AnyElement {
		SharedString::new_static(self).into_any()
	}
}

impl IntoElement for String {
	type Element = SharedString;

	fn into_element(self) -> Self::Element {
		self.into()
	}
}

impl IntoElement for Cow<'static, str> {
	type Element = SharedString;

	fn into_element(self) -> Self::Element {
		self.into()
	}
}

impl Sealed for SharedString {}

impl Element for SharedString {
	fn into_any(self) -> AnyElement {
		StyledText::new(self).into_any()
	}
}

/// Renders text with runs of different styles.
///
/// Callers are responsible for setting the correct style for each run.
/// For text with a uniform style, you can usually avoid calling this constructor
/// and just pass text directly.
#[derive(Debug)]
pub struct StyledText {
	text: SharedString,
	extras: Option<Box<StyledTextExtras>>,
	/// Whether a long press selects a word of the text, as
	/// [`StyledTextExt::selectable`](crate::android::StyledTextExt::selectable) says.
	pub(crate) selectable: bool,
	/// Set once the app asks for the layout.
	layout: OnceCell<TextLayout>,
}

/// What is told of the reports of a text's layout: one of the two at least.
pub(crate) struct LayoutReportsTo {
	pub(crate) layout: Option<TextLayout>,
	pub(crate) listener: Option<Rc<ElementListener<TextMetrics>>>,
}

#[derive(Debug, Clone, Default)]
struct StyledTextExtras {
	runs: Option<Vec<TextRun>>,
	delayed_highlights: Option<Vec<(Range<usize>, HighlightStyle)>>,
	delayed_font_family_overrides: Option<Vec<(Range<usize>, SharedString)>>,
	inline_images: InlineImages,
	/// The actions of the selection menu of a selectable text, as
	/// [`StyledTextExt::selection`](crate::android::StyledTextExt::selection) says.
	selection: Option<SelectionConfig>,
	layout_listener: Option<Rc<ElementListener<TextMetrics>>>,
}

impl StyledText {
	/// Construct a new styled text element from the given string.
	pub fn new(text: impl Into<SharedString>) -> Self {
		Self {
			text: text.into(),
			extras: None,
			selectable: false,
			layout: OnceCell::new(),
		}
	}

	/// Get the layout for this element. This can be used to map indices to pixels and vice versa.
	///
	/// It is the layout of this one element once it is rendered: a clone of the text has a layout of
	/// its own.
	///
	/// ```
	/// use gpui::prelude::*;
	/// use gpui::{MouseButton, MouseUpEvent, StyledText, Window, div};
	///
	/// struct Verse;
	///
	/// impl Render for Verse {
	/// 	fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
	/// 		let verse = StyledText::new("So much depends upon");
	/// 		let layout = verse.layout().clone();
	/// 		div()
	/// 			.child(verse)
	/// 			.on_mouse_up(MouseButton::Left, move |up: &MouseUpEvent, _, _| {
	/// 				if let Ok(letter) = layout.index_for_position(up.position) {
	/// 					println!("the letter at byte {letter}");
	/// 				}
	/// 			})
	/// 	}
	/// }
	/// ```
	pub fn layout(&self) -> &TextLayout {
		self.layout
			.get_or_init(|| TextLayout::new(self.text.clone()))
	}

	fn extras_mut(&mut self) -> &mut StyledTextExtras {
		self.extras.get_or_insert_default()
	}

	/// Gives the text the style `default_style`, with each of the `highlights` over the range of
	/// bytes it comes with. The ranges are in the order they are in the text, and no two of them
	/// overlap.
	///
	/// # Panics
	///
	/// Panics if a range starts before the one before it ends, ends past the text, or starts or
	/// ends between the bytes of a character.
	#[must_use]
	pub fn with_default_highlights(
		self, default_style: &TextStyle,
		highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
	) -> Self {
		debug_assert!(
			self.extras
				.as_deref()
				.is_none_or(|extras| extras.delayed_highlights.is_none()),
			"Can't use `with_default_highlights` and `with_highlights`"
		);
		let runs = Self::compute_runs(&self.text, default_style, highlights);
		self.with_runs(runs)
	}

	/// Gives the text the style it inherits, with each of the `highlights` over the range of
	/// bytes it comes with. The ranges are in the order they are in the text, and no two of them
	/// overlap.
	///
	/// # Panics
	///
	/// Panics if a range starts before the one before it ends, ends past the text, or starts or
	/// ends between the bytes of a character.
	#[must_use]
	pub fn with_highlights(
		mut self, highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
	) -> Self {
		debug_assert!(
			self.extras
				.as_deref()
				.is_none_or(|extras| extras.runs.is_none()),
			"Can't use `with_highlights` and `with_default_highlights`"
		);
		let highlights: Vec<_> = highlights.into_iter().collect();
		let mut ix = 0;
		for (range, _) in &highlights {
			assert!(
				self.text.get(ix..range.start).is_some() && self.text.get(range.clone()).is_some(),
				"invalid highlight {range:?}"
			);
			ix = range.end;
		}
		self.extras_mut().delayed_highlights = Some(highlights);
		self
	}

	/// This text with `images` in the place of their ranges, as
	/// [`StyledTextExt::with_inline_images`](crate::android::StyledTextExt::with_inline_images)
	/// says.
	///
	/// # Panics
	///
	/// Panics if a range is empty, starts before the one before it ends, ends past the text, or
	/// starts or ends between the bytes of a character.
	pub(crate) fn with_images(mut self, images: InlineImages) -> Self {
		let mut ix = 0;
		for (range, _) in &images {
			assert!(
				!range.is_empty()
					&& self.text.get(ix..range.start).is_some()
					&& self.text.get(range.clone()).is_some(),
				"invalid inline image {range:?}"
			);
			ix = range.end;
		}
		if !images.is_empty() || self.extras.is_some() {
			self.extras_mut().inline_images = images;
		}
		self
	}

	/// This text with each of `placeholders`, images that draw nothing, in the place of its range
	/// among its inline images.
	///
	/// # Panics
	///
	/// Panics as [`with_images`](Self::with_images) does for the ranges and the images'.
	pub(crate) fn with_placeholders(
		mut self, placeholders: impl IntoIterator<Item = (Range<usize>, InlineImage)>,
	) -> Self {
		let mut images = self
			.extras
			.as_deref_mut()
			.map_or_else(Vec::new, |extras| mem::take(&mut extras.inline_images));
		images.extend(placeholders);
		images.sort_by_key(|(range, _)| range.start);
		self.with_images(images)
	}

	pub(crate) fn text(&self) -> &str {
		&self.text
	}

	/// This text, which is selectable, with `config`'s actions in its selection menu.
	pub(crate) fn with_selection(mut self, config: SelectionConfig) -> Self {
		self.selectable = true;
		self.extras_mut().selection = Some(config);
		self
	}

	pub(crate) fn selection(&self) -> Option<&SelectionConfig> {
		self.extras.as_deref()?.selection.as_ref()
	}

	/// The listener of the actions of the text's selection menu, if it has any.
	pub(crate) fn selection_listener(&self) -> Option<ElementListener<ChosenAction>> {
		self.selection()
			.map(|config| config.listener(self.text.clone()))
	}

	/// This text, whose layout `listener` is told of.
	pub(crate) fn with_layout_listener(mut self, listener: ElementListener<TextMetrics>) -> Self {
		self.extras_mut().layout_listener = Some(Rc::new(listener));
		self
	}

	/// What the reports of the text's layout go to, or `None` if the host has to report none.
	pub(crate) fn layout_reports_to(&self) -> Option<LayoutReportsTo> {
		let listener = self
			.extras
			.as_deref()
			.and_then(|extras| extras.layout_listener.clone());
		let layout = self.layout.get().cloned();
		(layout.is_some() || listener.is_some()).then_some(LayoutReportsTo { layout, listener })
	}

	fn compute_runs(
		text: &str, default_style: &TextStyle,
		highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
	) -> Vec<TextRun> {
		let mut runs = Vec::new();
		let mut ix = 0;
		for (range, mut highlight) in highlights {
			if ix < range.start {
				debug_assert!(text.is_char_boundary(range.start));
				runs.push(default_style.clone().to_run(range.start - ix));
			}
			debug_assert!(text.is_char_boundary(range.end));
			let shadows = mem::take(&mut highlight.shadows);
			let font_size = highlight.font_size.take();
			let baseline_shift = highlight.baseline_shift.take();
			let letter_spacing = highlight.letter_spacing.take();
			let mut run = default_style
				.clone()
				.highlight(highlight)
				.to_run(range.len());
			run.shadows = shadows;
			run.font_size = font_size;
			run.baseline_shift = baseline_shift;
			run.letter_spacing = letter_spacing;
			runs.push(run);
			ix = range.end;
		}
		if ix < text.len() {
			runs.push(default_style.to_run(text.len() - ix));
		}
		runs
	}

	/// Override the font family for specific byte ranges of the text.
	///
	/// This is resolved lazily when the text is rendered, so the overrides are applied
	/// on top of the inherited text style from the parent element.
	/// Can be combined with [`with_highlights`](Self::with_highlights).
	///
	/// The overrides must be sorted by range start and non-overlapping.
	/// Each override range must fall on character boundaries.
	#[must_use]
	pub fn with_font_family_overrides(
		mut self, overrides: impl IntoIterator<Item = (Range<usize>, SharedString)>,
	) -> Self {
		let overrides: Vec<_> = overrides
			.into_iter()
			.inspect(|(range, _)| {
				debug_assert!(self.text.is_char_boundary(range.start));
				debug_assert!(self.text.is_char_boundary(range.end));
			})
			.collect();
		self.extras_mut().delayed_font_family_overrides = Some(overrides);
		self
	}

	/// `runs`, split where an override starts or ends within one.
	fn with_families(
		runs: Vec<TextRun>, mut overrides: &[(Range<usize>, SharedString)],
	) -> Vec<TextRun> {
		let mut overridden = Vec::with_capacity(runs.len());
		let mut ix = 0;
		for run in runs {
			let run_end = ix + run.len;
			while ix < run_end {
				while let Some(((range, _), rest)) = overrides.split_first()
					&& range.end <= ix
				{
					overrides = rest;
				}
				let mut part = run.clone();
				let part_end = match overrides.first() {
					Some((range, family)) if range.start <= ix => {
						part.font.family = family.clone();
						range.end
					}
					Some((range, _)) => range.start,
					None => run_end,
				};
				part.len = part_end.min(run_end) - ix;
				ix += part.len;
				overridden.push(part);
			}
		}
		overridden
	}

	/// Set the text runs for this piece of text.
	///
	/// # Panics
	///
	/// Panics if the runs are not as long as the text together, or if one ends between the
	/// bytes of a character.
	#[must_use]
	pub fn with_runs(mut self, runs: Vec<TextRun>) -> Self {
		let mut text = self.text.as_str();
		for run in &runs {
			text = text.get(run.len..).expect("invalid text run");
		}
		assert!(text.is_empty(), "invalid text run");
		self.extras_mut().runs = Some(runs);
		self
	}

	/// The text, the runs it has in a place that gives it the style `inherited`, which are the
	/// ones it was given or the ones its highlights make of that style, and its inline images.
	pub(crate) fn into_runs(
		self, inherited: &TextStyle,
	) -> (SharedString, Option<Vec<TextRun>>, InlineImages) {
		let Some(extras) = self.extras else {
			return (self.text, None, Vec::new());
		};
		let StyledTextExtras {
			runs,
			delayed_highlights,
			delayed_font_family_overrides,
			inline_images,
			selection: _,
			layout_listener: _,
		} = *extras;
		let mut runs = runs.or_else(|| {
			let highlights = delayed_highlights?;
			Some(Self::compute_runs(&self.text, inherited, highlights))
		});
		if let Some(overrides) = delayed_font_family_overrides {
			let whole = runs.unwrap_or_else(|| vec![inherited.to_run(self.text.len())]);
			runs = Some(Self::with_families(whole, &overrides));
		}
		(self.text, runs, inline_images)
	}
}

impl Clone for StyledText {
	fn clone(&self) -> Self {
		Self {
			text: self.text.clone(),
			extras: self.extras.clone(),
			selectable: self.selectable,
			layout: OnceCell::new(),
		}
	}
}

impl From<SharedString> for StyledText {
	fn from(text: SharedString) -> Self {
		Self::new(text)
	}
}

impl From<&'static str> for StyledText {
	fn from(text: &'static str) -> Self {
		Self::new(text)
	}
}

impl From<String> for StyledText {
	fn from(text: String) -> Self {
		Self::new(text)
	}
}

impl Sealed for StyledText {}

impl Element for StyledText {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::Text(self)))
	}
}

/// A text whose parts a tap clicks, as the links of a paragraph are.
#[derive(Debug)]
pub struct InteractiveText {
	element_id: ElementId,
	pub(crate) text: StyledText,
	pub(crate) presses: TextPresses,
}

/// The ranges of an [`InteractiveText`] that taps and long presses press.
#[derive(Debug, Default)]
pub(crate) struct TextPresses {
	pub(crate) clicks: Option<PressedRanges>,
	/// Those that
	/// [`InteractiveTextExt::on_long_press`](crate::android::InteractiveTextExt::on_long_press)
	/// gives.
	pub(crate) long_presses: Option<PressedRanges>,
}

impl TextPresses {
	pub(crate) fn clickable(&self) -> &[Range<usize>] {
		self.clicks.as_ref().map_or(&[], |clicks| &clicks.ranges)
	}

	pub(crate) fn long_pressable(&self) -> &[Range<usize>] {
		self.long_presses
			.as_ref()
			.map_or(&[], |long_presses| &long_presses.ranges)
	}
}

/// The ranges of bytes of an [`InteractiveText`] that a gesture presses, and the listener that is
/// given the index of the one pressed among them.
#[derive(Debug)]
pub(crate) struct PressedRanges {
	pub(crate) ranges: Vec<Range<usize>>,
	pub(crate) listener: ElementListener<usize>,
}

impl PressedRanges {
	/// The `ranges` of `text` that `listener` is told the presses of, which a panic calls
	/// `pressable` ranges.
	///
	/// # Panics
	///
	/// Panics if a range starts after it ends, ends past the text, or starts or ends between the
	/// bytes of a character.
	pub(crate) fn new(
		text: &StyledText, ranges: Vec<Range<usize>>,
		listener: impl Fn(usize, &mut Window, &mut App) + 'static, pressable: &str,
	) -> Self {
		for range in &ranges {
			assert!(
				text.text.get(range.clone()).is_some(),
				"invalid {pressable} range {range:?}"
			);
		}
		Self {
			ranges,
			listener: ElementListener::new(move |&index, window, cx| listener(index, window, cx)),
		}
	}
}

impl InteractiveText {
	/// Creates a new `InteractiveText` from the given text.
	pub fn new(id: impl Into<ElementId>, text: StyledText) -> Self {
		Self {
			element_id: id.into(),
			text,
			presses: TextPresses::default(),
		}
	}

	/// Calls `listener` with the index in `ranges` of the range of bytes of the text that a tap
	/// clicks, once for each range that holds where the finger came down. A finger that comes down
	/// on no range leaves the touch to the elements around the text. A later call replaces the
	/// ranges and the listener of an earlier one.
	///
	/// # Panics
	///
	/// Panics if a range starts after it ends, ends past the text, or starts or ends between the
	/// bytes of a character.
	#[must_use]
	pub fn on_click(
		mut self, ranges: Vec<Range<usize>>,
		listener: impl Fn(usize, &mut Window, &mut App) + 'static,
	) -> Self {
		self.presses.clicks = Some(PressedRanges::new(
			&self.text,
			ranges,
			listener,
			"clickable",
		));
		self
	}

	pub(crate) fn id(&self) -> &ElementId {
		&self.element_id
	}

	pub(crate) fn into_parts(self) -> (ElementId, StyledText, TextPresses) {
		(self.element_id, self.text, self.presses)
	}
}

impl Sealed for InteractiveText {}

impl Element for InteractiveText {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::Node(NodeElement::InteractiveText(Box::new(
			self,
		))))
	}
}
