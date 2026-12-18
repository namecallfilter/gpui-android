use gpui_android_wire::{
	DefiniteLength, FrameId, FrameLengths, FrameQuantity, Length, NodeId, Prop, PropChange, PropId,
};

use crate::apply_error::ApplyError;

/// A node's props that can take their length from another node's laid-out frame.
#[derive(Debug, Default)]
pub(crate) struct FrameProps {
	own: Own,
	follows: Vec<Followed>,
}

/// The values that the batches give a node's props that can follow a frame, each of which it shows
/// while it follows none. A prop that no batch gives a value has its default.
#[derive(Debug, Default)]
struct Own {
	width: Option<Length>,
	height: Option<Length>,
	padding_top: Option<DefiniteLength>,
	padding_right: Option<DefiniteLength>,
	padding_bottom: Option<DefiniteLength>,
	padding_left: Option<DefiniteLength>,
	translate_x: Option<DefiniteLength>,
	translate_y: Option<DefiniteLength>,
	border_gap_length: Option<f32>,
	translate_x_relative_to: Option<f32>,
	translate_y_relative_to: Option<f32>,
	list_refresh_offset: Option<f32>,
}

/// A prop of a node that follows a frame.
#[derive(Debug)]
pub(crate) struct Followed {
	prop: Following,
	pub(crate) from: FromFrame,
	/// The node whose frame the prop follows, if it follows one.
	pub(crate) source: Option<NodeId>,
	/// The value that the host was last told the prop shows.
	shown: Prop<'static>,
}

/// A length that is `scale` times `quantity` of the frame that `frame` names, plus `offset` dp.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FromFrame {
	pub(crate) frame: FrameId,
	pub(crate) quantity: FrameQuantity,
	pub(crate) scale: f32,
	pub(crate) offset: f32,
}

/// A prop that can follow a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Following {
	Width,
	Height,
	PaddingTop,
	PaddingRight,
	PaddingBottom,
	PaddingLeft,
	TranslateX,
	TranslateY,
	TranslateXRelativeTo,
	TranslateYRelativeTo,
	BorderGapLength,
	ListRefreshOffset,
}

impl FrameProps {
	pub(crate) fn follows(&self) -> &[Followed] {
		&self.follows
	}

	/// Has the prop at `index` of [`follows`](Self::follows) follow the frame of `source`, or none,
	/// and returns its own value if it follows none and showed another.
	pub(crate) fn follow_source(
		&mut self, index: usize, source: Option<NodeId>,
	) -> Option<Prop<'static>> {
		self.follows[index].source = source;
		source.map_or_else(|| self.show(index, None), |_| None)
	}

	/// Records that the prop at `index` of [`follows`](Self::follows) shows `length` dp, or its own
	/// value while it has none, and returns what it shows if that changed.
	pub(crate) fn show(&mut self, index: usize, length: Option<f32>) -> Option<Prop<'static>> {
		let followed = &mut self.follows[index];
		let shown = length.map_or_else(|| self.own.get(followed.prop), |dp| followed.prop.at(dp));
		(shown != followed.shown).then(|| {
			followed.shown = shown;
			shown
		})
	}

	/// Applies `change`, one of a batch's changes to the props of `node`. A value for a prop that
	/// follows a frame is what the host shows for it from then on, until a layout resolves the
	/// frame again. A prop whose length goes shows its own value again, and is pushed with it to
	/// `restores` if it showed another.
	///
	/// # Errors
	///
	/// Fails if a length is for a prop that cannot follow a frame, for one that another of the
	/// node's lengths is for, or for a size from a left edge.
	pub(crate) fn change(
		&mut self, node: NodeId, change: PropChange<'_>,
		restores: &mut Vec<(NodeId, Prop<'static>)>,
	) -> Result<(), ApplyError> {
		let prop = match change {
			PropChange::Set(prop) => prop,
			PropChange::Reset(prop) => prop.default_value(),
			PropChange::Bind(_) => return Ok(()),
		};
		if let Prop::FrameLengths(lengths) = prop {
			return self.follow(node, lengths, restores);
		}
		if let Some(prop) = self.own.set(prop)
			&& let Some(followed) = self.follows.iter_mut().find(|f| f.prop == prop)
		{
			followed.shown = self.own.get(prop);
		}
		Ok(())
	}

	fn follow(
		&mut self, node: NodeId, lengths: FrameLengths<'_>,
		restores: &mut Vec<(NodeId, Prop<'static>)>,
	) -> Result<(), ApplyError> {
		let mut follows: Vec<Followed> = Vec::with_capacity(lengths.iter().len());
		for length in lengths.iter() {
			let prop = length.prop;
			let following = Following::of(prop)
				.ok_or(ApplyError::FrameLengthForUnsupportedProp { node, prop })?;
			if follows.iter().any(|earlier| earlier.prop == following) {
				return Err(ApplyError::TwoFrameLengthsForProp { node, prop });
			}
			if following.lays_out() && length.quantity == FrameQuantity::Left {
				return Err(ApplyError::SizeFromFrameLeft { node, prop });
			}
			let was = self.follows.iter().find(|was| was.prop == following);
			follows.push(Followed {
				prop: following,
				from: FromFrame {
					frame: length.frame,
					quantity: length.quantity,
					scale: length.scale,
					offset: length.offset,
				},
				source: None,
				shown: was.map_or_else(|| self.own.get(following), |was| was.shown),
			});
		}
		for was in &self.follows {
			let own = self.own.get(was.prop);
			if was.shown != own && !follows.iter().any(|followed| followed.prop == was.prop) {
				restores.push((node, own));
			}
		}
		self.follows = follows;
		Ok(())
	}
}

impl Own {
	fn set(&mut self, prop: Prop<'_>) -> Option<Following> {
		match prop {
			Prop::Width(length) => {
				self.width = Some(length);
				Some(Following::Width)
			}
			Prop::Height(length) => {
				self.height = Some(length);
				Some(Following::Height)
			}
			Prop::PaddingTop(length) => {
				self.padding_top = Some(length);
				Some(Following::PaddingTop)
			}
			Prop::PaddingRight(length) => {
				self.padding_right = Some(length);
				Some(Following::PaddingRight)
			}
			Prop::PaddingBottom(length) => {
				self.padding_bottom = Some(length);
				Some(Following::PaddingBottom)
			}
			Prop::PaddingLeft(length) => {
				self.padding_left = Some(length);
				Some(Following::PaddingLeft)
			}
			Prop::TranslateX(length) => {
				self.translate_x = Some(length);
				Some(Following::TranslateX)
			}
			Prop::TranslateY(length) => {
				self.translate_y = Some(length);
				Some(Following::TranslateY)
			}
			Prop::TranslateXRelativeTo(length) => {
				self.translate_x_relative_to = length;
				Some(Following::TranslateXRelativeTo)
			}
			Prop::TranslateYRelativeTo(length) => {
				self.translate_y_relative_to = length;
				Some(Following::TranslateYRelativeTo)
			}
			Prop::BorderGapLength(length) => {
				self.border_gap_length = Some(length);
				Some(Following::BorderGapLength)
			}
			Prop::ListRefreshOffset(offset) => {
				self.list_refresh_offset = Some(offset);
				Some(Following::ListRefreshOffset)
			}
			_ => None,
		}
	}

	fn get(&self, prop: Following) -> Prop<'static> {
		let default = || prop.id().default_value();
		match prop {
			Following::Width => self.width.map_or_else(default, Prop::Width),
			Following::Height => self.height.map_or_else(default, Prop::Height),
			Following::PaddingTop => self.padding_top.map_or_else(default, Prop::PaddingTop),
			Following::PaddingRight => self.padding_right.map_or_else(default, Prop::PaddingRight),
			Following::PaddingBottom => self
				.padding_bottom
				.map_or_else(default, Prop::PaddingBottom),
			Following::PaddingLeft => self.padding_left.map_or_else(default, Prop::PaddingLeft),
			Following::TranslateX => self.translate_x.map_or_else(default, Prop::TranslateX),
			Following::TranslateY => self.translate_y.map_or_else(default, Prop::TranslateY),
			Following::TranslateXRelativeTo => {
				Prop::TranslateXRelativeTo(self.translate_x_relative_to)
			}
			Following::TranslateYRelativeTo => {
				Prop::TranslateYRelativeTo(self.translate_y_relative_to)
			}
			Following::BorderGapLength => self
				.border_gap_length
				.map_or_else(default, Prop::BorderGapLength),
			Following::ListRefreshOffset => self
				.list_refresh_offset
				.map_or_else(default, Prop::ListRefreshOffset),
		}
	}
}

impl Followed {
	/// Whether the prop is laid out, so that its length can move frames.
	pub(crate) fn lays_out(&self) -> bool {
		self.prop.lays_out()
	}
}

impl FromFrame {
	/// The length in dp from a frame whose quantity is `pixels`, laid out with `density` pixels to
	/// the dp.
	pub(crate) fn length(&self, pixels: f32, density: f32) -> f32 {
		self.scale * pixels / density + self.offset
	}
}

impl Following {
	fn of(prop: PropId) -> Option<Self> {
		match prop {
			PropId::Width => Some(Self::Width),
			PropId::Height => Some(Self::Height),
			PropId::PaddingTop => Some(Self::PaddingTop),
			PropId::PaddingRight => Some(Self::PaddingRight),
			PropId::PaddingBottom => Some(Self::PaddingBottom),
			PropId::PaddingLeft => Some(Self::PaddingLeft),
			PropId::TranslateX => Some(Self::TranslateX),
			PropId::TranslateY => Some(Self::TranslateY),
			PropId::TranslateXRelativeTo => Some(Self::TranslateXRelativeTo),
			PropId::TranslateYRelativeTo => Some(Self::TranslateYRelativeTo),
			PropId::BorderGapLength => Some(Self::BorderGapLength),
			PropId::ListRefreshOffset => Some(Self::ListRefreshOffset),
			_ => None,
		}
	}

	fn lays_out(self) -> bool {
		matches!(
			self,
			Self::Width
				| Self::Height
				| Self::PaddingTop
				| Self::PaddingRight
				| Self::PaddingBottom
				| Self::PaddingLeft
		)
	}

	fn id(self) -> PropId {
		match self {
			Self::Width => PropId::Width,
			Self::Height => PropId::Height,
			Self::PaddingTop => PropId::PaddingTop,
			Self::PaddingRight => PropId::PaddingRight,
			Self::PaddingBottom => PropId::PaddingBottom,
			Self::PaddingLeft => PropId::PaddingLeft,
			Self::TranslateX => PropId::TranslateX,
			Self::TranslateY => PropId::TranslateY,
			Self::TranslateXRelativeTo => PropId::TranslateXRelativeTo,
			Self::TranslateYRelativeTo => PropId::TranslateYRelativeTo,
			Self::BorderGapLength => PropId::BorderGapLength,
			Self::ListRefreshOffset => PropId::ListRefreshOffset,
		}
	}

	fn at(self, dp: f32) -> Prop<'static> {
		match self {
			Self::Width => Prop::Width(Length::Dp(dp)),
			Self::Height => Prop::Height(Length::Dp(dp)),
			Self::PaddingTop => Prop::PaddingTop(DefiniteLength::Dp(dp)),
			Self::PaddingRight => Prop::PaddingRight(DefiniteLength::Dp(dp)),
			Self::PaddingBottom => Prop::PaddingBottom(DefiniteLength::Dp(dp)),
			Self::PaddingLeft => Prop::PaddingLeft(DefiniteLength::Dp(dp)),
			Self::TranslateX => Prop::TranslateX(DefiniteLength::Dp(dp)),
			Self::TranslateY => Prop::TranslateY(DefiniteLength::Dp(dp)),
			Self::TranslateXRelativeTo => Prop::TranslateXRelativeTo(Some(dp)),
			Self::TranslateYRelativeTo => Prop::TranslateYRelativeTo(Some(dp)),
			Self::BorderGapLength => Prop::BorderGapLength(dp),
			Self::ListRefreshOffset => Prop::ListRefreshOffset(dp),
		}
	}
}
