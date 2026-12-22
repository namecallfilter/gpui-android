use crate::{Keystroke, Modifiers};

/// A key as an Android `KeyEvent` tells of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AndroidKey {
	/// The `KEYCODE_` constant of the key.
	pub(crate) code: i32,
	/// The `META_` flags of the modifiers that are down.
	pub(crate) meta: i32,
	/// The character that the key types with no modifier but shift and num lock, or 0.
	pub(crate) plain: i32,
	/// The character that the key types with the modifiers that are down, or 0.
	pub(crate) typed: i32,
}

const META_SHIFT_ON: i32 = 0x1;
const META_ALT_ON: i32 = 0x2;
const META_FUNCTION_ON: i32 = 0x8;
const META_CTRL_ON: i32 = 0x1000;
const META_META_ON: i32 = 0x1_0000;

const KEYCODE_A: i32 = 29;
const KEYCODE_Z: i32 = 54;
const KEYCODE_F1: i32 = 131;
const KEYCODE_F12: i32 = 142;

impl AndroidKey {
	/// The keystroke of the key, named as GPUI names it on Linux, or `None` for a key that has no name
	/// there and types nothing, such as back, the volume keys and a modifier.
	pub(crate) fn keystroke(self) -> Option<Keystroke> {
		let Self {
			code,
			meta,
			plain,
			typed,
		} = self;
		let key = match code {
			19 => "up".to_owned(),
			20 => "down".to_owned(),
			21 => "left".to_owned(),
			22 => "right".to_owned(),
			// The letter that a layout gives the key, or the Latin one in its place in a layout of
			// another script.
			KEYCODE_A..=KEYCODE_Z => {
				let index = u8::try_from(code - KEYCODE_A).expect("there are 26 letters");
				char::from(b'a' + index).to_string()
			}
			61 => "tab".to_owned(),
			62 => "space".to_owned(),
			66 | 160 => "enter".to_owned(),
			67 => "backspace".to_owned(),
			92 => "pageup".to_owned(),
			93 => "pagedown".to_owned(),
			111 => "escape".to_owned(),
			112 => "delete".to_owned(),
			122 => "home".to_owned(),
			123 => "end".to_owned(),
			124 => "insert".to_owned(),
			KEYCODE_F1..=KEYCODE_F12 => format!("f{}", code - KEYCODE_F1 + 1),
			// GPUI names none of these, so they are named as `KeyboardEvent.key` names them on the
			// web, in lower case as GPUI's own names are, and the D-pad's center, which it does
			// not name, after Android's `KEYCODE_DPAD_CENTER`.
			23 => "dpadcenter".to_owned(),
			85 => "mediaplaypause".to_owned(),
			86 => "mediastop".to_owned(),
			87 => "mediatracknext".to_owned(),
			88 => "mediatrackprevious".to_owned(),
			89 => "mediarewind".to_owned(),
			90 => "mediafastforward".to_owned(),
			126 => "mediaplay".to_owned(),
			127 => "mediapause".to_owned(),
			130 => "mediarecord".to_owned(),
			_ => printed(plain)?.to_lowercase().to_string(),
		};
		let modifiers = modifiers(meta);
		// By GPUI's convention shift is part of a letter and of a named key, and not of a key that
		// types another character with it.
		let cased = key.chars().count() > 1 || key.to_lowercase() != key.to_uppercase();
		Some(Keystroke {
			modifiers: Modifiers {
				shift: modifiers.shift && cased,
				..modifiers
			},
			key,
			key_char: printed(typed).map(String::from),
		})
	}
}

/// The modifiers that are down by the `META_` flags of an Android input event.
pub(crate) fn modifiers(meta: i32) -> Modifiers {
	let held = |flag| meta & flag != 0;
	Modifiers {
		control: held(META_CTRL_ON),
		alt: held(META_ALT_ON),
		shift: held(META_SHIFT_ON),
		platform: held(META_META_ON),
		function: held(META_FUNCTION_ON),
	}
}

/// The character `code`, if it is one that a key prints. Android gives 0 for a key that types nothing,
/// and a number that is no character for a dead key.
fn printed(code: i32) -> Option<char> {
	let typed = u32::try_from(code).ok().and_then(char::from_u32)?;
	(!typed.is_control()).then_some(typed)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::OperatingSystem;

	const CAPS_LOCK: i32 = 0x10_0000;

	/// The keystroke of the key `code` with `meta` down, which types `plain` and `typed`, written as
	/// `Keystroke::parse_with_os` reads it, with the character that it types after an arrow.
	fn keystroke(code: i32, meta: i32, plain: Option<char>, typed: Option<char>) -> Option<String> {
		let typed_as =
			|typed: Option<char>| typed.map_or(0, |typed| u32::from(typed).cast_signed());
		let key = AndroidKey {
			code,
			meta,
			plain: typed_as(plain),
			typed: typed_as(typed),
		};
		let keystroke = key.keystroke()?;
		let typed = keystroke.key_char.as_deref().unwrap_or_default();
		Some(format!(
			"{}->{typed}",
			keystroke.unparse(OperatingSystem::Android)
		))
	}

	#[test]
	fn a_letter_is_named_by_its_key_whatever_it_types() {
		let a = KEYCODE_A;
		assert_eq!(
			keystroke(a, 0, Some('a'), Some('a')).as_deref(),
			Some("a->a")
		);
		let shifted = keystroke(a, META_SHIFT_ON, Some('A'), Some('A'));
		assert_eq!(shifted.as_deref(), Some("shift-a->A"));
		let locked = keystroke(a, CAPS_LOCK, Some('a'), Some('A'));
		assert_eq!(locked.as_deref(), Some("a->A"));
		let bound = keystroke(a, META_CTRL_ON | META_META_ON, Some('a'), None);
		assert_eq!(bound.as_deref(), Some("ctrl-super-a->"));
		let cyrillic = keystroke(a, 0, Some('ф'), Some('ф'));
		assert_eq!(cyrillic.as_deref(), Some("a->ф"));
	}

	#[test]
	fn a_key_that_types_another_character_with_shift_is_named_by_it() {
		let one = 8;
		assert_eq!(
			keystroke(one, 0, Some('1'), Some('1')).as_deref(),
			Some("1->1")
		);
		let shifted = keystroke(one, META_SHIFT_ON, Some('!'), Some('!'));
		assert_eq!(shifted.as_deref(), Some("!->!"));
		let alt = keystroke(one, META_ALT_ON, Some('1'), Some('¡'));
		assert_eq!(alt.as_deref(), Some("alt-1->¡"));
	}

	#[test]
	fn a_key_that_types_nothing_is_named_if_gpui_has_a_name_for_it() {
		let (tab, f5, volume_up, dead) = (61, KEYCODE_F1 + 4, 24, i32::MIN | 0xb4);
		assert_eq!(
			keystroke(tab, META_SHIFT_ON, None, None).as_deref(),
			Some("shift-tab->")
		);
		assert_eq!(keystroke(f5, 0, None, None).as_deref(), Some("f5->"));
		assert_eq!(keystroke(volume_up, 0, None, None), None);
		let (center, play_pause, next) = (23, 85, 87);
		assert_eq!(
			keystroke(center, 0, None, None).as_deref(),
			Some("dpadcenter->")
		);
		assert_eq!(
			keystroke(play_pause, 0, None, None).as_deref(),
			Some("mediaplaypause->")
		);
		assert_eq!(
			keystroke(next, META_SHIFT_ON, None, None).as_deref(),
			Some("shift-mediatracknext->")
		);
		let dead = AndroidKey {
			code: 68,
			meta: 0,
			plain: dead,
			typed: dead,
		};
		assert_eq!(dead.keystroke(), None);
	}
}
