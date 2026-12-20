//! Material 3 Expressive components for gpui-android apps, which take their style from the app's
//! [`Theme`].
//!
//! # Components
//!
//! A component is a type that implements [`RenderOnce`](gpui::RenderOnce). It is made with a
//! constructor for each of its kinds, as [`Button::filled`] makes a filled button, and changed
//! with builder methods:
//! - The constructor takes the element's id and what the component cannot be without. A component
//!   that shows text takes it there, and one that shows none takes the label that accessibility
//!   services read. A component with no state, no input and no role or label of its own for
//!   accessibility services takes no id, as a divider or a badge does.
//! - `icon` takes an [`IconSlot`]: a [`gpui::Svg`], which the component gives its size and color,
//!   or any element in a box of that size and color, from [`IconSlot::custom`]. A bar's actions
//!   take a [`BarAction`]: an [`IconButton`], which the bar colors, or any element from
//!   [`BarAction::custom`]. A slot that Material fills with any content takes an
//!   `impl IntoElement`, as [`TextField::leading_icon`] and [`TextField::trailing_icon`] do, whose
//!   element the app sizes and colors. A component that draws a string can draw any element in
//!   its place, as [`Button::content`] and [`TopAppBar::title_content`] do, and still gives
//!   accessibility services the string. A component that
//!   lays out any number of elements, as a card does in a column, takes them as its children
//!   through [`ParentElement`](gpui::ParentElement), as a div does. A navigation drawer takes the
//!   rest of the UI as its children, and the content of its sheet in a [`DrawerSheet`], which takes
//!   it as its own children. A swipe-to-dismiss box takes the content that a swipe moves as its
//!   children, and what is behind it in [`SwipeToDismissBox::background_content`]. A
//!   [`HorizontalPager`] or a tab pager takes its pages as its children, and a tab pager its tabs
//!   with [`TabPager::tab`] and [`TabPager::tabs`].
//!   A scaffold takes a screen's content as its children, and its bars, its floating action button
//!   and its snackbar host with builder methods. A list-detail pane scaffold takes its list in
//!   [`ListDetailPaneScaffold::new`] and the detail in [`ListDetailPaneScaffold::detail`].
//!   A button group, which lays out its
//!   buttons itself, takes them with [`ButtonGroup::button`] and [`ButtonGroup::buttons`], as a
//!   connected button group does with [`ConnectedButtonGroup::button`] and
//!   [`ConnectedButtonGroup::buttons`], a tab row does with [`TabRow::tab`] and
//!   [`TabRow::tabs`], a short navigation bar does with [`ShortNavigationBar::item`] and
//!   [`ShortNavigationBar::items`], a wide navigation rail does with [`WideNavigationRail::item`]
//!   and [`WideNavigationRail::items`], a navigation suite does with [`NavigationSuite::item`] and
//!   [`NavigationSuite::items`], a modal rail does with [`ModalWideNavigationRail::item`]
//!   and [`ModalWideNavigationRail::items`], a toolbar does with
//!   [`FlexibleBottomAppBar::item`] or [`FloatingToolbar::item`] and their `items`, and a top app
//!   bar does with [`TopAppBar::action`] and [`TopAppBar::actions`]. A split button takes its
//!   leading button in [`SplitButton::new`].
//! - `button_size` takes a [`ButtonSize`], one of Material's five sizes of a button, a toggle
//!   button or an icon button. A split button is the size of its leading button.
//! - `on_click` takes a listener, as GPUI's elements do. `disabled` has the component do nothing
//!   for now, look so, and tell accessibility services so.
//! - A component that is on or off, or checked, is told its state by the app, and tells the app
//!   of a change with `on_change`, which takes a listener of the state it is to have first, as
//!   `impl Fn(&bool, &mut Window, &mut App) + 'static`. A slider is told its value in the same way,
//!   and its `on_change` takes a listener of the value it is to have, as
//!   `impl Fn(&f32, &mut Window, &mut App) + 'static`.
//! - A progress indicator is made `determinate`, with the progress the app gives it, or
//!   `indeterminate`, and takes the label that accessibility services read. A progress goes from 0
//!   to 1: one under 0 is shown as 0, one over 1 as 1, and one that is not a number as 0. The
//!   indicator tells services that it is a progress indicator and, if it is determinate, its
//!   progress in the range from 0 to 1. `color` and `track_color` draw it in the app's colors.
//! - `colors` takes a component's colors in place of its kind's, as Compose's `*Colors` do: a
//!   struct such as [`ButtonColors`], whose fields are public and whose constructors are each
//!   kind's colors in a scheme. `shape` takes the radius of its corners, `content_padding` the
//!   space around its content, and a bar's `safe_area_sides` the sides of the
//!   [safe area](gpui::android::SafeAreaElement) that pad it, as Compose's `windowInsets` do.
//!
//! A component reads the theme each time it renders, so a change of the theme, or of the window's
//! appearance, shows when it next renders. Its sizes, colors, opacities, shapes and timings are
//! those of the Compose Material 3 component, and so is what it tells accessibility services; the
//! header comment of its file names the Compose files it is adapted from. A component is pressed
//! as Compose's is, with Android's ripple in the color of its content, but for a switch, which
//! shows its press in a circle of that color around its thumb. An element that the app makes
//! clickable ripples as a component does in [`state::ripple`] of its content's color.
//!
//! In a window that is laid out from right to left a component is mirrored, as Compose's is, and what
//! these docs say of its left is its right, as [`LayoutDirection`](gpui::android::LayoutDirection) has
//! it. The app's own icons are not, but for those that it gives
//! [`auto_mirrored`](gpui::android::StyledExt::auto_mirrored), as it gives an arrow that points back.
//!
//! ## Style
//!
//! A component that can be clicked takes up a box at least 48 dp wide and tall, as Compose's
//! `minimumInteractiveComponentSize` has it. What the component draws, such as a button's
//! container, 40 dp tall at its small size, is centered in the box and fills its width, unless it
//! is a size of its own, as an icon button's container, 40 dp square at its small size, is, or
//! fills the box, as a card's container does. It takes touches in at least 48 dp around it, which
//! is all of the box unless the box is made bigger.
//!
//! The style that the app gives the component through [`Styled`](gpui::Styled) is the box's:
//! - The box's width and flex, and its place in its parent, size and place what the component
//!   draws, and so does its height where what is drawn fills the box, as a card's container does.
//!   Otherwise a box made taller, or wider where what is drawn is a size of its own, leaves it its
//!   own size, centered.
//!   A box is never narrower or shorter than the component's least size, or than a larger least
//!   size that the app's style gives in pixels or rems. A least size that the app's style gives as
//!   a fraction of the parent, which is not known until layout, is not kept; an element around the
//!   component that stretches it across can take it.
//! - A margin is outside the box.
//! - The component lays out what it draws in the box itself, so the box's display, direction and
//!   alignment of its children are the component's, whatever the app's style says.
//! - Any other style, such as a background, a border or padding, is the box's and not what the
//!   component draws, whose colors come from the theme.
//!
//! The box is laid out as any element is, so in a parent that stretches its children across it,
//! as a flex column does unless it is told otherwise, the component is as wide as the parent.
//!
//! A component that is never clicked, such as a progress indicator or a divider, has no box around
//! what it draws, and the style that the app gives it is its own.
//!
//! ## Interactivity
//!
//! Each component implements [`InteractiveElement`](gpui::InteractiveElement) and
//! [`StatefulInteractiveElement`](gpui::StatefulInteractiveElement), so the app can give it
//! listeners, focus, a test tag, accessibility, bindings and the rest of what those traits and the
//! traits that build on them give an element. A control, such as a button, a chip, a checkbox, a
//! slider, a text field or a navigation drawer item, gives them to the element that accessibility
//! services read it as, which it is clicked through: a button's container, a slider's track, a
//! text field's input or a drawer item's row. They join what the control gives that element, as
//! [`Interactivity::merge`](gpui::Interactivity::merge) says, so that the two are one node. A
//! control that has no such element, as a checkbox with no listener, gives them to what it draws,
//! and a range slider, which has one for each thumb, gives them to its box. Any other component,
//! such as a bar, a sheet, a dialog, a menu or a progress indicator, gives them to the element
//! that the style that the app gives it goes to.
//!
//! A text field and a search bar see their focus through the
//! [`focus_handle`](gpui::android::TextInputState::focus_handle) of their state, which their input
//! tracks. A handle that the app gives them with
//! [`track_focus`](gpui::InteractiveElement::track_focus) takes its place, and they no longer see
//! their focus, so the app focuses them through their state's handle.
//!
//! A component's own `on_click` is its listener, which
//! [`StatefulInteractiveElement::on_click`](gpui::StatefulInteractiveElement::on_click) adds
//! another beside. A component keeps the id that its constructor takes:
//! [`InteractiveElement::id`](gpui::InteractiveElement::id) wraps it in a
//! [`Stateful`](gpui::Stateful), which is not an element.
//!
//! # Example
//!
//! ```
//! use gpui::prelude::*;
//! use gpui::{Context, Window, div};
//! use gpui_android_components::Button;
//!
//! struct Screen;
//!
//! impl Render for Screen {
//! 	fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
//! 		div()
//! 			.flex()
//! 			.flex_col()
//! 			.child(Button::filled("save", "Save"))
//! 	}
//! }
//! ```
//!
//! # Features
//!
//! - `material-symbols`: enables the `material_symbols` module, the `gpui-android-material-symbols`
//!   crate: every Material Symbol, of which the app's library keeps those the app uses, for use as
//!   component icons.

mod badge;
mod bar_action;
mod bottom_sheet;
mod button;
mod button_group;
mod button_size;
mod card;
mod carousel;
mod checkbox;
mod chip;
mod circular_progress_indicator;
mod circular_wavy_progress_indicator;
mod color;
mod connected_button_group;
mod date_picker;
mod dialog;
mod divider;
mod down_while_shown;
mod expansion;
mod floating_action_button;
mod floating_action_button_menu;
mod horizontal_pager;
mod icon_button;
mod icon_slot;
mod interactive;
mod laid_out_width;
mod linear_progress_indicator;
mod linear_wavy_progress_indicator;
mod list_detail_pane_scaffold;
mod list_item;
mod loading_indicator;
mod menu;
mod motion;
mod navigation_drawer;
mod navigation_item;
mod navigation_suite;
mod navigator;
mod polygon;
pub mod prelude;
mod progress;
mod radio_button;
mod route;
mod scaffold;
mod search_bar;
mod shape;
mod short_navigation_bar;
mod side_back;
mod side_sheet;
mod slider;
mod snackbar;
mod split_button;
pub mod state;
mod swipe_to_dismiss_box;
mod switch;
mod tab;
mod tab_navigator;
mod tab_pager;
mod tab_row;
mod text_field;
mod theme;
mod time_picker;
mod toggle_button;
mod toolbar;
mod tooltip;
mod top_app_bar;
mod typography;
mod wave;
mod wide_navigation_rail;
mod window_size_class;

pub use badge::{Badge, BadgedBox};
pub use bar_action::BarAction;
pub use bottom_sheet::{ModalBottomSheet, SheetState, SheetValue};
pub use button::{Button, ButtonColors};
pub use button_group::ButtonGroup;
pub use button_size::ButtonSize;
pub use card::{Card, CardColors};
pub use carousel::{Carousel, CarouselState};
pub use checkbox::{Checkbox, TriStateCheckbox};
pub use chip::{AssistChip, FilterChip, InputChip, SuggestionChip};
pub use circular_progress_indicator::CircularProgressIndicator;
pub use circular_wavy_progress_indicator::CircularWavyProgressIndicator;
pub use color::ColorScheme;
pub use connected_button_group::ConnectedButtonGroup;
pub use date_picker::{CalendarDate, DatePicker, DatePickerIcons, DatePickerState, DisplayMode};
pub use dialog::{AlertDialog, BasicAlertDialog, DismissRequest};
pub use divider::Divider;
pub use floating_action_button::{ExtendedFloatingActionButton, FloatingActionButton};
pub use floating_action_button_menu::{
	FloatingActionButtonMenu, FloatingActionButtonMenuItem, HorizontalAlignment,
	ToggleFloatingActionButton,
};
#[cfg(feature = "material-symbols")]
pub use gpui_android_material_symbols as material_symbols;
pub use horizontal_pager::{HorizontalPager, PagerState};
pub use icon_button::{IconButton, IconButtonColors, IconButtonWidthOption, IconToggleButton};
pub use icon_slot::IconSlot;
pub use linear_progress_indicator::LinearProgressIndicator;
pub use linear_wavy_progress_indicator::LinearWavyProgressIndicator;
pub use list_detail_pane_scaffold::ListDetailPaneScaffold;
pub use list_item::ListItem;
pub use loading_indicator::LoadingIndicator;
pub use menu::{DropdownMenu, DropdownMenuItem, ExposedDropdownMenu};
pub use motion::MotionScheme;
pub use navigation_drawer::{
	DismissibleNavigationDrawer, DrawerSheet, DrawerState, DrawerValue, ModalNavigationDrawer,
	NavigationDrawerItem, PermanentNavigationDrawer,
};
pub use navigation_suite::{NavigationSuite, NavigationSuiteItem, NavigationSuiteType};
pub use navigator::{Navigator, RouteTransition};
pub use polygon::{CornerRounding, MaterialShape, Morph, RoundedPolygon, Rounding};
pub use radio_button::RadioButton;
pub use route::{LinkParams, Links, Route};
pub use scaffold::{FabPosition, Scaffold, TopBar};
pub use search_bar::SearchBar;
pub use shape::Shapes;
pub use short_navigation_bar::{ShortNavigationBar, ShortNavigationBarItem};
pub use side_sheet::{ModalSideSheet, StandardSideSheet};
pub use slider::{RangeSlider, Slider};
pub use snackbar::{
	SnackbarData, SnackbarDuration, SnackbarHost, SnackbarHostState, SnackbarResult,
	SnackbarVisuals,
};
pub use split_button::SplitButton;
pub use swipe_to_dismiss_box::{SwipeToDismissBox, SwipeToDismissBoxState, SwipeToDismissBoxValue};
pub use switch::Switch;
pub use tab::Tab;
pub use tab_navigator::TabNavigator;
pub use tab_pager::TabPager;
pub use tab_row::TabRow;
pub use text_field::TextField;
pub use theme::{ColorMode, Colors, Theme};
pub use time_picker::{TimeInput, TimePicker, TimePickerSelectionMode, TimePickerState};
pub use toggle_button::{ToggleButton, ToggleRole};
pub use toolbar::{FlexibleBottomAppBar, FloatingToolbar, FloatingToolbarExitDirection};
pub use tooltip::{PlainTooltip, RichTooltip, TooltipBox, TooltipState};
pub use top_app_bar::{TopAppBar, TopAppBarScroll};
pub use typography::{TypeStyle, TypeStyleExt, Typography};
pub use wide_navigation_rail::{
	ModalWideNavigationRail, VerticalArrangement, WideNavigationRail, WideNavigationRailItem,
};
pub use window_size_class::{SizeClass, WindowSizeClass};
