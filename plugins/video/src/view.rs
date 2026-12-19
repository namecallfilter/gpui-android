use gpui::android::{NativeView, native_view};
use gpui::{Hsla, black};
use serde::Serialize;

/// The name that the plugin's Android library registers the factory of a player's views as, which
/// show its video on a `SurfaceView`.
pub const NATIVE_VIEW: &str = "io.github.namecallfilter.gpui.video.player";

/// The name that the plugin's Android library registers the factory of a player's views as, which
/// show its video on a `TextureView`.
pub const NATIVE_TEXTURE_VIEW: &str = "io.github.namecallfilter.gpui.video.player.texture";

/// How an element of [`Player::view_with`](crate::Player::view_with) shows the player's video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerViewOptions {
	/// How the video fits the element where the two have other aspect ratios.
	pub resize_mode: ResizeMode,
	/// What the video is drawn on. Another type makes a new `PlayerView` for the element.
	pub surface_type: SurfaceType,
	/// Whether the screen stays on while the element's view is in a window, such as for a video
	/// that the user watches without touching the phone.
	pub keep_screen_on: bool,
	/// The color of the view until the player shows the first frame of its video.
	pub shutter_color: Hsla,
}

impl Default for PlayerViewOptions {
	/// A video that fits the element, drawn on a `SurfaceView` that lets the screen go off, and black
	/// until it shows.
	fn default() -> Self {
		Self {
			resize_mode: ResizeMode::Fit,
			surface_type: SurfaceType::Surface,
			keep_screen_on: false,
			shutter_color: black(),
		}
	}
}

/// How a video fits an element of another aspect ratio, as Media3's `AspectRatioFrameLayout` fits
/// it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResizeMode {
	/// The whole video, as large as fits, with bars beside it or above and below it.
	#[default]
	Fit,
	/// As wide as the element, and as high as the video's aspect ratio makes it.
	FixedWidth,
	/// As high as the element, and as wide as the video's aspect ratio makes it.
	FixedHeight,
	/// Stretched to fill the element.
	Fill,
	/// As large as fills the element, cut off at its sides or at its top and bottom.
	Zoom,
}

/// What a `PlayerView` draws its player's video on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SurfaceType {
	/// A `SurfaceView`, which takes the least power, but is drawn apart from the app's other views,
	/// so it is not clipped to rounded corners, faded or moved with them.
	#[default]
	Surface,
	/// A `TextureView`, which is drawn with the app's other views, so it is clipped, faded and moved
	/// with them, for more power.
	Texture,
}

pub(crate) fn player_view(player: u64, options: &PlayerViewOptions) -> NativeView {
	let PlayerViewOptions {
		resize_mode,
		surface_type,
		keep_screen_on,
		shutter_color,
	} = *options;
	let name = match surface_type {
		SurfaceType::Surface => NATIVE_VIEW,
		SurfaceType::Texture => NATIVE_TEXTURE_VIEW,
	};
	native_view(name).arguments(&Arguments {
		player,
		resize_mode,
		keep_screen_on,
		shutter_color,
	})
}

#[derive(Serialize)]
struct Arguments {
	player: u64,
	resize_mode: ResizeMode,
	keep_screen_on: bool,
	// As GPUI writes an `Rgba`: `#rrggbbaa`.
	shutter_color: Hsla,
}
