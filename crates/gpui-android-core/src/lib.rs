//! GPUI's API shape for Android, rendered with real Android views.
//!
//! The value types (geometry, colors, styles and the [`Styled`] helper methods) and parts of the
//! entity and element API are adapted from GPUI; each adapted file names its upstream file in a
//! header comment. What GPUI does not have is in [`android`].
//!
//! This is the engine of gpui-android. An app takes it through the `gpui-android` crate, which
//! re-exports it whole and adds, with features, the crates that are built on it.

extern crate self as gpui;

mod action;
pub mod android;
mod app;
mod application;
mod asset_cache;
mod assets;
mod color;
mod element;
mod element_id;
mod elements;
mod event_targets;
mod executor;
mod focus;
mod geometry;
mod global;
mod image_location;
#[cfg(debug_assertions)]
pub mod inspector_reflection;
mod interactive;
mod key_dispatch;
mod keymap;
mod listeners;
mod node_props;
mod path_builder;
mod platform;
pub mod prelude;
mod scene;
mod shared_uri;
mod style;
mod styled;
mod subscription;
mod svg_renderer;
mod tab_order;
mod text_layout;
mod text_system;
mod tree;
pub mod util;
mod view;
mod window;

/// What the macros name in the code that they write in other crates.
#[doc(hidden)]
pub mod private {
	pub use anyhow;
	pub use inventory;
	pub use schemars;
	pub use serde_json;
}

pub use action::*;
pub use anyhow::Result;
pub use app::*;
pub use application::Application;
pub use asset_cache::Resource;
pub use assets::{AssetSource, ImageId, RenderImage};
pub use color::*;
pub use element::*;
pub use element_id::ElementId;
pub use elements::*;
pub use executor::{BackgroundExecutor, ForegroundExecutor, Task, TaskExt};
pub use focus::{FocusHandle, FocusOutEvent, Focusable, WeakFocusHandle};
pub use geometry::*;
pub use global::*;
pub use gpui_macros::{IntoElement, Render};
pub use gpui_shared_string::SharedString;
pub use gpui_util::arc_cow::ArcCow;
pub use interactive::*;
pub use keymap::{ContextEntry, KeyBinding, KeyBindingContextPredicate, KeyContext};
pub use path_builder::*;
pub use platform::*;
pub use refineable::*;
pub use scene::*;
pub use shared_uri::SharedUri;
pub use style::*;
pub use styled::*;
pub use subscription::Subscription;
pub use text_layout::{TextLayout, TextLine};
pub use text_system::*;
pub use view::AnyView;
pub use window::*;
