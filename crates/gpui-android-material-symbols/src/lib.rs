//! [Material Symbols](https://fonts.google.com/icons) for gpui-android apps, built into the app's
//! library, so that the app bundles no SVGs of its own for them. An app takes them as
//! `gpui::material_symbols`, with the `material-symbols` feature of `gpui-android`.
//!
//! A symbol is a constant named after it, such as [`ARROW_BACK`], or [`SYMBOL_10K`] for a name
//! that starts with a digit. Its [`svg`](Symbol::svg) is an `svg` element that shows it unfilled,
//! and [`svg_filled`](Symbol::svg_filled) one that shows it filled, which the app sizes and colors
//! as any `svg`, or gives a component that takes an icon. The element holds the symbol's vector
//! path itself, so the app's [`AssetSource`](gpui::AssetSource) need not serve it, and the app's
//! library keeps the paths of the symbols that the app uses and no others.
//!
//! The symbols are all those of Google's
//! [material-design-icons](https://github.com/google/material-design-icons), under the Apache
//! License 2.0, in Material's outlined style at weight 400, grade 0 and an optical size of 24 dp,
//! with their paths unchanged. `generate.sh` takes them from the commit that it names into
//! `symbols.tsv`, of which the build script makes the constants.
//!
//! A symbol that points a way, such as [`ARROW_BACK`], is not mirrored in a window that is laid out
//! from right to left unless the app makes its element
//! [`auto_mirrored`](gpui::android::StyledExt::auto_mirrored).
//!
//! # Examples
//!
//! ```
//! use gpui::android::StyledExt;
//! use gpui::prelude::*;
//! use gpui::{Svg, px, rgb};
//! use gpui_android_material_symbols::ARROW_BACK;
//!
//! fn back_icon() -> Svg {
//! 	ARROW_BACK
//! 		.svg()
//! 		.size(px(24.))
//! 		.text_color(rgb(0x1d_1b20))
//! 		.auto_mirrored()
//! }
//! ```

#![doc(html_no_source)]

mod symbol;

pub use symbol::Symbol;

include!(concat!(env!("OUT_DIR"), "/symbols.rs"));
