//! Exercises custom font loading from APK `assets/fonts/` and runtime `TextSystem::add_fonts`
//! using Ahem-based test fonts: weights, italic fallback, variable font axes, `StyledText` runs,
//! `text_input`, `list` rows, unknown families, malformed font rejection, and families that the
//! host registers as it runs.

use std::borrow::Cow;

use gpui::android::{FontVariations, SafeAreaElement, StyledExt, TextInputState, text_input};
use gpui::prelude::*;
use gpui::{
	App, Application, Div, Entity, Font, FontWeight, ListAlignment, ListState, Result,
	SharedString, Stateful, StyledText, TextRun, TextStyle, Window, WindowHandle, WindowOptions,
	black, div, font, list, px, rgb, white,
};

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

const AHEM: &str = "Ahem";
const AHEM_VARIABLE: &str = "Ahem Variable";
const AHEM_EARLY: &str = "Ahem Early";
const AHEM_LATE: &str = "Ahem Late";
const AHEM_NEVER: &str = "Ahem Never";
const AHEM_QUIET: &str = "Ahem Quiet";
const AHEM_WIDTH: &str = "Ahem Width";
/// Families that no font of the app has, which the host's tests register.
const AHEM_REGISTERED: &str = "Ahem Registered";
const AHEM_FILE: &str = "Ahem File";
const EARLY: &[u8] = include_bytes!("../fonts/AhemEarly.ttf");
const LATE: &[u8] = include_bytes!("../fonts/AhemLate.ttf");
const NEVER: &[u8] = include_bytes!("../fonts/AhemNever.ttf");
// Renamed `head` table so Android cannot build the font.
const BROKEN: &[u8] = include_bytes!("../fonts/AhemNeverBroken.ttf");
// Renamed `cmap` table so Android builds the font but cannot build a family from it.
const NO_CMAP: &[u8] = include_bytes!("../fonts/AhemNeverNoCmap.ttf");
const WIDE: &[u8] = include_bytes!("../fonts/AhemWide.ttf");
const QUIET_BOLD: &[u8] = include_bytes!("../fonts/AhemQuietBold.ttf");
const SIZE: f32 = 20.;

/// The app's one screen.
#[derive(Debug)]
pub struct Fonts {
	input: Entity<TextInputState>,
	late_input: Entity<TextInputState>,
	rows: ListState,
	early: bool,
	added: SharedString,
}

impl Fonts {
	fn add(&mut self, fonts: Vec<Cow<'static, [u8]>>, cx: &mut Context<Self>) {
		self.added = match cx.text_system().add_fonts(fonts) {
			Ok(()) => "Added: fonts".into(),
			Err(error) => format!("Added: none, {error}").into(),
		};
		cx.notify();
	}
}

impl Render for Fonts {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let weights = [
			("Regular", FontWeight::NORMAL),
			("Medium", FontWeight::MEDIUM),
			("Semibold", FontWeight::SEMIBOLD),
			("Bold", FontWeight::BOLD),
			("Black", FontWeight::BLACK),
		];
		let variable = [
			("V4", FontWeight::NORMAL),
			("V6", FontWeight::SEMIBOLD),
			("V9", FontWeight::BLACK),
		];
		let row = cx.processor(|_: &mut Self, _, _, _| {
			line("Row").font_family(AHEM_LATE).into_any_element()
		});
		div()
			.flex()
			.flex_col()
			.gap_y(px(8.))
			.size_full()
			.safe_area_padding()
			.p_4()
			.bg(white())
			.text_color(black())
			.text_size(px(SIZE))
			.children(
				weights.map(|(text, weight)| line(text).font_family(AHEM).font_weight(weight)),
			)
			.child(line("Italic").font_family(AHEM).italic())
			.child(div().flex().gap_x(px(8.)).children(
				variable.map(|(text, weight)| {
					line(text).font_family(AHEM_VARIABLE).font_weight(weight)
				}),
			))
			.child(div().flex().child(runs("RunBold", font(AHEM).bold())))
			.child(text_input(&self.input).hint("Hint").font_family(AHEM))
			.child(line("Unknown").font_family("No such family"))
			.child(
				div()
					.flex()
					.flex_wrap()
					.gap(px(8.))
					.child(button("Add early").on_click(cx.listener(
						|fonts: &mut Self, _, _, cx| {
							fonts.add(vec![Cow::Borrowed(EARLY)], cx);
							fonts.early = true;
						},
					)))
					.child(button("Add fonts").on_click(cx.listener(
						|fonts: &mut Self, _, _, cx| {
							fonts.add(vec![Cow::Borrowed(LATE), Cow::Borrowed(WIDE)], cx);
						},
					)))
					.child(button("Add unreadable").on_click(cx.listener(
						|fonts: &mut Self, _, _, cx| {
							fonts.add(vec![Cow::Borrowed(NEVER), Cow::Borrowed(BROKEN)], cx);
						},
					)))
					.child(button("Add without cmap").on_click(cx.listener(
						|fonts: &mut Self, _, _, cx| {
							fonts.add(vec![Cow::Borrowed(NO_CMAP)], cx);
						},
					)))
					.child(button("Add quietly").on_click(|_, _, cx| {
						cx.text_system()
							.add_fonts(vec![Cow::Borrowed(QUIET_BOLD)])
							.expect("the bold face of Ahem Quiet is a font that the host reads");
					})),
			)
			.child(line(self.added.clone()))
			.children(self.early.then(|| line("Early").font_family(AHEM_EARLY)))
			.child(line("Late").font_family(AHEM_LATE))
			.child(div().flex().child(runs("RunLate", font(AHEM_LATE))))
			.child(
				text_input(&self.late_input)
					.hint("Later")
					.font_family(AHEM_LATE),
			)
			.child(list(self.rows.clone(), row).h(px(SIZE * 2.)))
			.child(line("Never").font_family(AHEM_NEVER))
			.child(
				line("Quiet")
					.font_family(AHEM_QUIET)
					.font_weight(FontWeight::BOLD),
			)
			.child(
				div()
					.flex()
					.gap_x(px(8.))
					.child(line("Reg").font_family(AHEM_REGISTERED))
					.child(line("Fil").font_family(AHEM_FILE))
					.child(line("W1").font_family(AHEM_WIDTH))
					.child(
						line("W2")
							.font_family(AHEM_WIDTH)
							.font_variations(FontVariations::new([("wdth", 150.)])),
					),
			)
	}
}

fn line(text: impl Into<SharedString>) -> Div {
	div().flex().child(text.into())
}

fn runs(text: &'static str, rest: Font) -> StyledText {
	StyledText::new(text).with_runs(vec![
		TextRun {
			font: font(AHEM),
			..TextStyle::default().to_run(3)
		},
		TextRun {
			font: rest,
			..TextStyle::default().to_run(text.len() - 3)
		},
	])
}

fn button(label: &'static str) -> Stateful<Div> {
	div().id(label).p(px(8.)).bg(rgb(0x00dd_dddd)).child(label)
}

/// Opens the app's window, with the inputs empty and nothing added since the app started.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Fonts>> {
	cx.open_window(WindowOptions::default(), |_, cx| {
		cx.new(|cx| Fonts {
			input: cx.new(TextInputState::new),
			late_input: cx.new(TextInputState::new),
			rows: ListState::new(1, ListAlignment::Top, px(0.)),
			early: false,
			added: "Added: nothing".into(),
		})
	})
}
