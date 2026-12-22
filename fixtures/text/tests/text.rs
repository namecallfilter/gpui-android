use gpui::android::{NodeId, TestApp};
use gpui_android_wire::{
	self as wire, Batch, InlineAlignment, InlineImage, Op, Prop, PropChange, RadialShape,
	RadialSize, Rgba, TextAlign, TextDecoration, TextRun,
};

// The root is node 0, and each text is in an element of its own, which is the node before the
// text's: the button's, and then those of the other texts in the order they are on the screen.
const RESTYLE_BUTTON: NodeId = NodeId(1);

const LINE: TextDecoration = TextDecoration {
	thickness: 1.,
	color: None,
	wavy: false,
};

fn batch(app: &mut TestApp) -> Vec<u8> {
	let mut batches = app.take_batches();
	assert_eq!(batches.len(), 1, "expected one batch");
	batches.remove(0)
}

fn opened() -> Vec<u8> {
	let mut app = TestApp::new();
	app.update(fixture_text::open)
		.expect("the app has no window yet");
	batch(&mut app)
}

fn texts(bytes: &[u8]) -> Vec<Vec<Prop<'_>>> {
	let batch = Batch::parse(bytes).expect("the engine writes well-formed batches");
	let mut texts = Vec::new();
	for op in batch.ops() {
		let Op::SetProps { mut props, .. } = op else {
			continue;
		};
		if let Some(PropChange::Set(Prop::Text(_))) = props.next() {
			let style = props.map(|change| match change {
				PropChange::Set(prop) => prop,
				PropChange::Reset(id) => panic!("a new node has no {id:?} to reset"),
				PropChange::Bind(binding) => panic!("the example binds no {:?}", binding.prop()),
			});
			texts.push(style.collect::<Vec<_>>());
		}
	}
	assert_eq!(texts.len(), 89, "the screen has eighty-nine texts");
	texts
}

fn runs<'text>(text: &[Prop<'text>]) -> Vec<TextRun<'text>> {
	text.iter()
		.find_map(|prop| match prop {
			Prop::TextRuns(sent) => Some(sent.iter().collect()),
			_ => None,
		})
		.unwrap_or_default()
}

#[test]
fn each_text_is_sent_the_style_it_is_given() {
	let bytes = opened();
	let texts = texts(&bytes);
	assert_eq!(texts[1], []);
	assert_eq!(texts[2], [Prop::FontWeight(700.)]);
	assert_eq!(texts[3], [Prop::FontItalic(true)]);
	assert_eq!(texts[4], [Prop::FontFamily("monospace")]);
	assert_eq!(texts[6], [Prop::LineHeight(2.5)]);
	assert_eq!(texts[7], [Prop::TextSize(20.), Prop::LineHeight(2.)]);
	assert_eq!(texts[8], [Prop::TextAlign(TextAlign::Center)]);
	assert_eq!(texts[9], [Prop::TextAlign(TextAlign::End)]);
	assert_eq!(texts[10], [Prop::TextWrap(false)]);
	assert_eq!(texts[11], [Prop::TextWrap(false)]);
	assert_eq!(texts[12], [Prop::TextWrap(false), Prop::TextEllipsis(true)]);
	assert_eq!(texts[13], [Prop::LineClamp(Some(2))]);
	assert_eq!(texts[14], [
		Prop::TextEllipsis(true),
		Prop::LineClamp(Some(2))
	]);
	assert_eq!(texts[15], [Prop::Underline(Some(LINE))]);
	assert_eq!(texts[16], [Prop::Strikethrough(Some(LINE))]);
	assert_eq!(texts[17], []);
	assert_eq!(texts[18], []);
	assert_eq!(texts[19], []);

	let bold = |start, end| TextRun {
		font_weight: Some(700.),
		..TextRun::new(start, end)
	};
	let yellow = Rgba(0xffff_00ff);
	let monospace = |start, end| TextRun {
		font_family: Some("monospace"),
		..TextRun::new(start, end)
	};
	let expected: [&[TextRun<'_>]; 13] = [
		&[bold(0, 22)],
		&[monospace(0, 4)],
		&[monospace(0, 8)],
		&[TextRun {
			font_italic: Some(true),
			..TextRun::new(0, 8)
		}],
		&[TextRun {
			text_color: Some(Rgba(0xff00_00ff)),
			..TextRun::new(0, 3)
		}],
		&[],
		&[TextRun {
			text_background: Some(yellow),
			..TextRun::new(6, 12)
		}],
		&[TextRun {
			underline: Some(LINE),
			..TextRun::new(0, 10)
		}],
		&[TextRun {
			strikethrough: Some(LINE),
			..TextRun::new(0, 6)
		}],
		&[],
		&[bold(0, 22)],
		&[],
		&[],
	];
	for (text, expected) in texts[20..33].iter().zip(expected) {
		assert_eq!(runs(text), expected);
	}
	assert_eq!(texts[23][0], Prop::FontFamily("monospace"));
	assert_eq!(texts[25], [Prop::TextBackground(yellow)]);
	assert_eq!(texts[29], []);
	for label in &texts[44..47] {
		assert_eq!(label, &[
			Prop::TextSize(11.),
			Prop::FontWeight(500.),
			Prop::LineHeight(16. / 11.),
			Prop::LetterSpacing(0.5 / 11.),
		]);
	}
	assert_eq!(texts[47], []);
	assert_eq!(texts[48], [Prop::TextWrap(false)]);
}

#[test]
fn each_image_is_sent_in_the_place_of_its_part_of_the_text() {
	let bytes = opened();
	let texts = texts(&bytes);

	let sized = |start, end, source, width, height| TextRun {
		image: Some(plain(source, Some(width), height)),
		..TextRun::new(start, end)
	};
	let image = |start, end, source, side| sized(start, end, source, side, side);
	let red = "file:///android_asset/red.png";
	let blue = "file:///android_asset/blue.png";
	let expected: [&[TextRun<'_>]; 10] = [
		&[image(3, 8, red, 16.)],
		&[image(3, 8, "", 16.)],
		&[image(5, 11, blue, 40.)],
		&[image(96, 102, blue, 40.)],
		&[image(0, 5, red, 16.), image(102, 107, red, 16.)],
		&[image(0, 7, "file:///android_asset/green.png", 16.)],
		&[
			TextRun {
				text_color: Some(Rgba(0xff00_00ff)),
				..TextRun::new(1, 2)
			},
			image(2, 8, blue, 16.),
		],
		&[image(0, 5, red, 16.), sized(10, 16, blue, 32., 16.)],
		&[sized(3, 8, red, 0., 0.)],
		&[image(5, 10, red, 16.)],
	];
	for (text, expected) in texts[33..].iter().zip(expected) {
		assert_eq!(runs(text), expected);
	}
}

#[test]
fn each_image_is_sent_with_how_it_is_sized_and_drawn() {
	let bytes = opened();
	let texts = texts(&bytes);

	let red = "file:///android_asset/red.png";
	let expected = [
		plain("file:///android_asset/wide.svg", None, 16.),
		InlineImage {
			font_scaled: true,
			..plain(red, Some(16.), 16.)
		},
		InlineImage {
			background: Some(Rgba(0xffff_00ff)),
			..plain(red, Some(32.), 16.)
		},
	];
	for (text, expected) in texts[49..52].iter().zip(expected) {
		assert_eq!(runs(text)[0].image, Some(expected));
	}
	assert_eq!(runs(&texts[52])[1], TextRun {
		image: Some(InlineImage {
			overlay: true,
			..plain("file:///android_asset/green.png", Some(8.), 8.)
		}),
		..TextRun::new(6, 10)
	});
}

#[test]
fn each_painted_text_is_sent_what_fills_its_letters_and_how_many_shadows_they_cast() {
	let bytes = opened();
	let texts = texts(&bytes);

	let sent: Vec<_> = texts[53..61]
		.iter()
		.map(|text| {
			let run = runs(text)[0];
			let kind = run.brush.map(|brush| match brush {
				wire::Brush::Solid(_) => "solid",
				wire::Brush::Linear { .. } => "linear",
				wire::Brush::Radial { .. } => "radial",
				wire::Brush::Image { .. } => "image",
				wire::Brush::LinearBetween { .. } => "linear between",
				wire::Brush::Sweep { .. } => "sweep",
				wire::Brush::Pattern { .. } => "pattern",
			});
			(kind, run.shadows.iter().len())
		})
		.collect();
	assert_eq!(sent, [
		(Some("linear"), 0),
		(Some("radial"), 0),
		(Some("image"), 0),
		(None, 2),
		(Some("linear"), 1),
		(None, 1),
		(Some("radial"), 0),
		(Some("radial"), 0),
	]);
	let circle = |text: &[Prop<'_>]| match runs(text)[0].brush {
		Some(wire::Brush::Radial { circle, .. }) => (circle.shape, circle.size),
		brush => panic!("a farthest-corner gradient is radial, not {brush:?}"),
	};
	assert_eq!(
		circle(&texts[59]),
		(RadialShape::Circle, RadialSize::FarthestCorner)
	);
	assert_eq!(
		circle(&texts[60]),
		(RadialShape::Ellipse, RadialSize::FarthestCorner)
	);
}

#[test]
fn the_last_texts_are_sent_where_they_are_cut_their_runs_sizes_and_shifts_and_where_images_are() {
	let bytes = opened();
	let texts = texts(&bytes);
	assert_eq!(texts[61], [
		Prop::TextWrap(false),
		Prop::TextEllipsis(true),
		Prop::EllipsisPlace(wire::EllipsisPlace::Start)
	]);
	assert_eq!(texts[62], [
		Prop::TextWrap(false),
		Prop::TextEllipsis(true),
		Prop::EllipsisPlace(wire::EllipsisPlace::Middle)
	]);
	assert_eq!(runs(&texts[63]), [
		TextRun {
			text_color: Some(Rgba(0xff00_00ff)),
			baseline_shift: Some(8.),
			..TextRun::new(1, 2)
		},
		TextRun {
			text_color: Some(Rgba(0x0000_ffff)),
			text_size: Some(48.),
			..TextRun::new(2, 3)
		},
	]);
	let aligned: Vec<_> = runs(&texts[64])
		.iter()
		.map(|run| run.image.map(|image| image.alignment))
		.collect();
	assert_eq!(aligned, [
		Some(InlineAlignment::Top),
		Some(InlineAlignment::Bottom)
	]);
}

/// An image from `source` that is `width` by `height` dp and has none of the other styles.
fn plain(source: &str, width: Option<f32>, height: f32) -> InlineImage<'_> {
	InlineImage {
		source,
		width,
		height,
		font_scaled: false,
		background: None,
		overlay: false,
		alignment: InlineAlignment::Center,
		stack: None,
	}
}

#[test]
fn the_button_gives_texts_another_style_other_words_or_other_runs_and_takes_them_back() {
	let mut app = TestApp::new();
	app.update(fixture_text::open)
		.expect("the app has no window yet");
	app.take_batches();
	let mut restyle = || {
		app.click(RESTYLE_BUTTON);
		let bytes = batch(&mut app);
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		batch.ops().map(|op| format!("{op:?}")).collect::<Vec<_>>()
	};

	assert_eq!(restyle(), [
		"SetProps { node: NodeId(36), props: [Set(FontWeight(700.0))] }",
		"SetProps { node: NodeId(38), props: [Set(LineHeight(2.5))] }",
		"SetProps { node: NodeId(40), props: [Set(TextAlign(Center)), Set(Underline(Some(TextDecoration { \
		 thickness: 1.0, color: None, wavy: false })))] }",
		"SetProps { node: NodeId(62), props: [Set(Text(\"Sphinx of black quartz\"))] }",
		"SetProps { node: NodeId(64), props: [Set(TextRuns([TextRun { start: 0, end: 22, text_color: \
		 None, text_background: None, font_weight: Some(700.0), font_italic: None, font_family: \
		 None, underline: None, strikethrough: None, image: None, brush: None, shadows: [], \
		 font_features: None, text_size: None, baseline_shift: None, letter_spacing: None }]))] }",
		"SetProps { node: NodeId(66), props: [Set(TextBackground(Rgba(0xffff00ff)))] }",
		"SetProps { node: NodeId(86), props: [Set(Text(\"Swapped :green:\")), Set(TextRuns([TextRun \
		 { start: 8, end: 15, text_color: None, text_background: None, font_weight: None, \
		 font_italic: None, font_family: None, underline: None, strikethrough: None, image: \
		 Some(InlineImage { source: \"file:///android_asset/green.png\", width: Some(16.0), height: \
		 16.0, font_scaled: false, background: None, overlay: false, alignment: Center, stack: None }), brush: None, shadows: [], \
		 font_features: None, text_size: None, baseline_shift: None, letter_spacing: None }]))] }",
		"SetProps { node: NodeId(88), props: [Set(LetterSpacing(0.125))] }",
		"SetProps { node: NodeId(96), props: [Reset(Text)] }",
		"SetProps { node: NodeId(160), props: [Set(TextBrush(Some(Linear { angle: 90.0, gradient: \
		 BrushGradient { tile: Clamp, stops: [ColorStop { at: 0.0, color: Rgba(0x00ff00ff) }, \
		 ColorStop { at: 1.0, color: Rgba(0x00ff00ff) }], offsets: [], area: None } })))] }",
	]);
	assert_eq!(restyle(), [
		"SetProps { node: NodeId(36), props: [Reset(FontWeight)] }",
		"SetProps { node: NodeId(38), props: [Reset(LineHeight)] }",
		"SetProps { node: NodeId(40), props: [Reset(TextAlign), Reset(Underline)] }",
		"SetProps { node: NodeId(62), props: [Set(Text(\"SPHINX OF BLACK QUARTZ\"))] }",
		"SetProps { node: NodeId(64), props: [Reset(TextRuns)] }",
		"SetProps { node: NodeId(66), props: [Reset(TextBackground)] }",
		"SetProps { node: NodeId(86), props: [Set(Text(\"Swap :red:\")), Set(TextRuns([TextRun { \
		 start: 5, end: 10, text_color: None, text_background: None, font_weight: None, \
		 font_italic: None, font_family: None, underline: None, strikethrough: None, image: \
		 Some(InlineImage { source: \"file:///android_asset/red.png\", width: Some(16.0), height: \
		 16.0, font_scaled: false, background: None, overlay: false, alignment: Center, stack: None }), brush: None, shadows: [], \
		 font_features: None, text_size: None, baseline_shift: None, letter_spacing: None }]))] }",
		"SetProps { node: NodeId(88), props: [Reset(LetterSpacing)] }",
		"SetProps { node: NodeId(96), props: [Set(Text(\"Emptied\"))] }",
		"SetProps { node: NodeId(160), props: [Reset(TextBrush)] }",
	]);
}
