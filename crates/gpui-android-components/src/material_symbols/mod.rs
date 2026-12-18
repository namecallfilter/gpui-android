//! [Material Symbols](https://fonts.google.com/icons) for gpui-android apps, built into the app's
//! library, so that the app bundles no SVGs of its own for them.
//!
//! A symbol is a constant named after it, such as [`ARROW_BACK`]. Its [`svg`](Symbol::svg) is an
//! `svg` element that shows it unfilled, and [`filled`](Symbol::filled) one that shows it filled,
//! which the app sizes and colors as any `svg`, or gives a component that takes an icon. The
//! element loads the symbol from the app's [`AssetSource`](gpui::AssetSource), so the app gives
//! [`MaterialSymbols`] to `Application::with_assets`, or calls [`MaterialSymbols::get`] from its own
//! source's `load`.
//!
//! The symbols are the ones that `symbols.txt` names, which are those that apps use most, in
//! Material's outlined style at weight 400, grade 0 and an optical size of 24 dp. They come from
//! Google's [material-design-icons](https://github.com/google/material-design-icons), under the
//! Apache License 2.0, unchanged. `generate.sh` adds a symbol that is added to `symbols.txt`.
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
//! use gpui_android_components::material_symbols::ARROW_BACK;
//!
//! fn back_icon() -> Svg {
//! 	ARROW_BACK
//! 		.svg()
//! 		.size(px(24.))
//! 		.text_color(rgb(0x1d_1b20))
//! 		.auto_mirrored()
//! }
//! ```

mod symbol;
mod symbols;

pub use symbol::{MaterialSymbols, Symbol};
pub use symbols::*;
