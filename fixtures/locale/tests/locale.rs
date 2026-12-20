use gpui::android::{Environment, LayoutDirection, TestApp};
use gpui_android_wire::{Batch, Op, Prop, PropChange};

fn texts(app: &mut TestApp) -> Vec<String> {
	let mut texts = Vec::new();
	for bytes in app.take_batches() {
		let batch = Batch::parse(&bytes).expect("the engine writes well-formed batches");
		for op in batch.ops() {
			let Op::SetProps { props, .. } = op else {
				continue;
			};
			texts.extend(props.filter_map(|change| match change {
				PropChange::Set(Prop::Text(text)) => Some(text.to_owned()),
				_ => None,
			}));
		}
	}
	texts
}

fn in_locales(locales: &[&'static str], layout_direction: LayoutDirection) -> Environment {
	let mut environment = Environment::default();
	environment.layout_direction = layout_direction;
	environment.locales = locales.iter().map(|&tag| tag.into()).collect();
	environment
}

#[test]
fn the_screen_greets_the_user_in_the_first_of_their_languages_that_it_knows() {
	let mut app = TestApp::new();
	app.environment_changed(in_locales(
		&["de-CH", "fr-CH"],
		LayoutDirection::LeftToRight,
	));
	app.update(fixture_locale::open)
		.expect("the app has no window yet");
	assert_eq!(texts(&mut app)[..2], [
		"Bonjour",
		"de-CH fr-CH, left to right, changed 0"
	]);

	app.environment_changed(in_locales(&["ar-EG"], LayoutDirection::RightToLeft));
	assert_eq!(texts(&mut app), [
		"مرحبًا",
		"ar-EG, right to left, changed 1"
	]);
}
