use gpui::App;
use gpui::android::{AppExt, HostCall, HostMethod};
use serde::{Deserialize, Serialize};

/// One of the phone's decoders, as [`decoders`] lists it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct Decoder {
	/// Android's name of the decoder, such as `c2.android.avc.decoder`.
	pub name: String,
	/// Whether the decoder runs on hardware of its own, as Android says, rather than on the
	/// phone's processor, which decodes slower and with more power.
	pub hardware_accelerated: bool,
}

/// Asks for the phone's decoders of the media type `mime`, such as `video/hevc` or `audio/opus`,
/// of which there are none if the phone cannot play it. Android's `MediaCodecList` lists them, but
/// for those that decode only into a secure or tunneled output.
pub fn decoders(cx: &App, mime: &str) -> HostCall<Vec<Decoder>> {
	cx.call_host(&Decoders { mime })
}

#[derive(Serialize)]
struct Decoders<'a> {
	mime: &'a str,
}

impl HostMethod for Decoders<'_> {
	type Output = Vec<Decoder>;

	const NAME: &'static str = "io.github.namecallfilter.gpui.video.decoders";
}
