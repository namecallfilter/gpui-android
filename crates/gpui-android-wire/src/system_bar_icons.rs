use crate::value::wire_enum;

wire_enum! {
	/// The shade of a system bar's icons, which an app matches to what it draws under the bar.
	pub enum SystemBarIcons {
		/// Dark icons, for a light surface: Android's light bar appearance.
		Dark = 0,
		/// Light icons, for a dark surface.
		Light = 1,
	}
}
