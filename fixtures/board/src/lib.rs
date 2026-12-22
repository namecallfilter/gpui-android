//! A board of two columns that scroll, one a list that draws only the cards in view and one a scroll
//! container, between which a finger that holds a card moves it. A column scrolls while the held
//! card is near its top or bottom. A tap opens a card, or stars it on its star, a hold on a card's
//! menu opens the menu, and a card of the list that is held by its number moves within the list alone. A tap on the first line,
//! which says what was last done, puts every card back.

use std::time::Duration;

use gpui::android::{
	AccessibleElement, Bound, Drag, DragEnded, DragReleased, DrivenElement, DrivenValue,
	GestureElement, ListElement, LongPressEvent, MeasuredElement, ReorderEvent, SafeAreaElement,
	Timing,
};
use gpui::prelude::*;
use gpui::{
	AnyElement, App, Application, Axis, Bounds, Context, Div, Entity, ListAlignment, ListOffset,
	ListState, Pixels, Point, Result, ScrollHandle, Subscription, Task, Window, WindowHandle,
	WindowOptions, div, list, point, px, rgb, size, white,
};

/// How many cards each column starts with. Those of the second are numbered after the first's.
pub const CARDS: usize = 30;
/// The height of a card, in dp.
pub const CARD_HEIGHT: f32 = 56.;
/// How far from a column's top or bottom the middle of a held card scrolls it, in dp.
pub const EDGE: f32 = 40.;

/// How far a held card scrolls a column each [`TICK`].
const STEP: Pixels = px(6.);
const TICK: Duration = Duration::from_millis(16);

/// How far a finger can move a card each way, in dp, which is farther than any screen is.
const REACH: f32 = 4000.;

/// Where the list's rows show the numbers that their cards are reordered by.
const GUTTER: Pixels = px(32.);

const NAMES: [&str; 2] = ["To do", "Done"];

#[gpui::android::main]
fn main() {
	Application::new().run(|cx| {
		open(cx).expect("the app has no window yet");
	});
}

/// The app's one screen.
#[derive(Debug)]
pub struct Board {
	cards: [Vec<usize>; 2],
	list: ListState,
	page: ScrollHandle,
	/// Where the columns' cards are in the window.
	columns: [Bounds<Pixels>; 2],
	/// How far the finger has moved the held card, in dp.
	x: Entity<DrivenValue>,
	y: Entity<DrivenValue>,
	lifted: Entity<DrivenValue>,
	held: Option<Held>,
	last: String,
	_subscriptions: [Subscription; 4],
}

/// The card that a finger holds.
#[derive(Debug)]
struct Held {
	card: usize,
	/// Where it was in the window as the finger picked it up.
	from: Bounds<Pixels>,
	/// The column under it.
	over: usize,
	_scroll: Task<()>,
}

impl Board {
	fn new(cx: &mut Context<Self>) -> Self {
		let [x, y] = [(); 2].map(|()| cx.new(|cx| DrivenValue::free(0., cx)));
		let spring = Timing::spring(800., 1.);
		let lifted = cx.new(|cx| DrivenValue::pressed(spring, spring, cx));
		let subscriptions = [
			cx.observe(&x, |board, _, cx| board.mark_column(cx)),
			// The host tells of a value that moves only while the app observes it, and `scroll_at_edge`
			// reads this one.
			cx.observe(&y, |_, _, _| {}),
			// The finger lets go of both values together, and of `y`, the drag across, last.
			cx.subscribe(&y, |board, _, released: &DragReleased, cx| {
				if released.cancelled {
					board.put_back(cx);
				}
			}),
			cx.subscribe(&y, |board, _, _: &DragEnded, cx| board.drop_card(cx)),
		];
		Self {
			cards: [0, CARDS].map(|first| (first..first + CARDS).collect()),
			list: ListState::new(CARDS, ListAlignment::Top, px(0.)),
			page: ScrollHandle::new(),
			columns: [Bounds::default(); 2],
			x,
			y,
			lifted,
			held: None,
			last: "Nothing yet".to_owned(),
			_subscriptions: subscriptions,
		}
	}

	/// How far down the column `column` is scrolled.
	fn scrolled(&self, column: usize) -> Pixels {
		if column == 0 {
			let top = self.list.logical_scroll_top();
			let cards = u16::try_from(top.item_ix).expect("a board has few cards");
			px(CARD_HEIGHT) * f32::from(cards) + top.offset_in_item
		} else {
			-self.page.offset().y
		}
	}

	fn scroll_by(&self, column: usize, distance: Pixels) {
		let cards = u16::try_from(self.cards[column].len()).expect("a board has few cards");
		let end = px(CARD_HEIGHT) * f32::from(cards) - self.columns[column].size.height;
		let to = (self.scrolled(column) + distance).min(end).max(px(0.));
		if column == 0 {
			let item_ix = index_at(to);
			let above = u16::try_from(item_ix).expect("a board has few cards");
			self.list.scroll_to(ListOffset {
				item_ix,
				offset_in_item: to - px(CARD_HEIGHT) * f32::from(above),
			});
		} else {
			self.page.set_offset(point(px(0.), -to));
		}
	}

	fn pick_up(&mut self, card: usize, event: &LongPressEvent, cx: &mut Context<Self>) {
		// An accessibility service or a key made the long press, and no finger moves the card.
		if event.position.is_none() {
			return;
		}
		let Some((column, index)) = self.place_of(card) else {
			return;
		};
		let bounds = self.columns[column];
		let above = u16::try_from(index).expect("a board has few cards");
		let top = px(CARD_HEIGHT) * f32::from(above) - self.scrolled(column);
		let left = if column == 0 { GUTTER } else { px(0.) };
		self.held = Some(Held {
			card,
			from: Bounds::new(
				bounds.origin + point(left, top),
				size(bounds.size.width - left, px(CARD_HEIGHT)),
			),
			over: column,
			_scroll: cx.spawn(async move |board, cx| {
				loop {
					cx.background_executor().timer(TICK).await;
					if board
						.update(cx, |board, cx| board.scroll_at_edge(cx))
						.is_err()
					{
						return;
					}
				}
			}),
		});
		self.last = format!("Holding Card {card}");
		cx.notify();
	}

	fn place_of(&self, card: usize) -> Option<(usize, usize)> {
		self.cards.iter().enumerate().find_map(|(column, cards)| {
			let index = cards.iter().position(|&other| other == card)?;
			Some((column, index))
		})
	}

	/// Where the middle of the held card is in the window.
	fn middle(&self, held: &Held, cx: &App) -> Point<Pixels> {
		let moved = [&self.x, &self.y].map(|value| px(value.read(cx).number()));
		held.from.center() + point(moved[0], moved[1])
	}

	fn column_at(&self, x: Pixels) -> usize {
		usize::from(x >= self.columns[1].left())
	}

	fn mark_column(&mut self, cx: &mut Context<Self>) {
		let Some(held) = &self.held else { return };
		let over = self.column_at(self.middle(held, cx).x);
		if over != held.over {
			self.held.as_mut().expect("a card is held").over = over;
			cx.notify();
		}
	}

	fn scroll_at_edge(&self, cx: &mut Context<Self>) {
		let Some(held) = &self.held else { return };
		let y = self.middle(held, cx).y;
		let bounds = self.columns[held.over];
		if y < bounds.top() + px(EDGE) {
			self.scroll_by(held.over, -STEP);
		} else if y > bounds.bottom() - px(EDGE) {
			self.scroll_by(held.over, STEP);
		} else {
			return;
		}
		cx.notify();
	}

	fn put_back(&mut self, cx: &mut Context<Self>) {
		if let Some(held) = self.held.take() {
			self.last = format!("Put Card {} back", held.card);
			cx.notify();
		}
	}

	fn drop_card(&mut self, cx: &mut Context<Self>) {
		if let Some(held) = self.held.take() {
			let middle = self.middle(&held, cx);
			self.move_card(held.card, middle);
			cx.notify();
		}
		for value in [&self.x, &self.y] {
			value.update(cx, |value, cx| value.set(0., cx));
		}
	}

	/// Moves `card` to the place that `middle` is on in the window.
	fn move_card(&mut self, card: usize, middle: Point<Pixels>) {
		let Some((from, index)) = self.place_of(card) else {
			return;
		};
		let to = self.column_at(middle.x);
		self.remove(from, index);
		let down = middle.y - self.columns[to].top() + self.scrolled(to);
		let place = index_at(down.max(px(0.))).min(self.cards[to].len());
		self.cards[to].insert(place, card);
		if to == 0 {
			self.list.splice(place..place, 1);
		}
		self.last = format!("Moved Card {card} to {} at {place}", NAMES[to]);
	}

	fn remove(&mut self, column: usize, index: usize) {
		self.cards[column].remove(index);
		if column == 0 {
			self.list.splice(index..index + 1, 0);
		}
	}

	fn card(&self, card: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
		let along = |axis, value| {
			Drag::new(axis, value)
				.bounds(-REACH..=REACH)
				.travel(px(2. * REACH))
		};
		let drag = along(Axis::Horizontal, &self.x)
			.across(along(Axis::Vertical, &self.y))
			.presses(&self.lifted)
			.after_long_press();
		let menu = div()
			.id(("menu", card))
			.px_2()
			.on_long_press(cx.listener(move |board: &mut Self, _, _, cx| {
				board.last = format!("Menu of Card {card}");
				cx.notify();
			}))
			.child(format!("Menu {card}"));
		let star = div()
			.id(("star", card))
			.on_click(cx.listener(move |board: &mut Self, _, _, cx| {
				board.last = format!("Starred Card {card}");
				cx.stop_propagation();
				cx.notify();
			}))
			.child(format!("\u{2606}{card}"));
		let held = self.held.as_ref().is_some_and(|held| held.card == card);
		face(card)
			.id(("card", card))
			.test_tag(format!("card-{card}"))
			.flex_1()
			.when(held, |face| face.opacity(0.))
			.on_click(cx.listener(move |board: &mut Self, _, _, cx| {
				board.last = format!("Opened Card {card}");
				cx.notify();
			}))
			.on_long_press(
				cx.listener(move |board: &mut Self, event, _, cx| board.pick_up(card, event, cx)),
			)
			.drag(drag)
			.child(star)
			.child(menu)
	}

	/// The held card, over the columns, which would clip it.
	fn floating(&self, held: &Held) -> Div {
		let along = [(-REACH, px(-REACH)), (REACH, px(REACH))];
		div()
			.absolute()
			.left(held.from.left())
			.top(held.from.top())
			.w(held.from.size.width)
			.h(held.from.size.height)
			.bind(&self.x, Bound::translate_x(along))
			.bind(&self.y, Bound::translate_y(along))
			.child(
				face(held.card)
					.size_full()
					.shadow_lg()
					.bind(&self.lifted, Bound::scale_x([(0., 1.), (1., 1.05)]))
					.bind(&self.lifted, Bound::scale_y([(0., 1.), (1., 1.05)])),
			)
	}

	fn column(&self, column: usize, cards: impl IntoElement, cx: &Context<Self>) -> Div {
		let over = self.held.as_ref().is_some_and(|held| held.over == column);
		let laid_out = cx.listener(move |board: &mut Self, bounds: &Bounds<Pixels>, _, _| {
			board.columns[column] = *bounds;
		});
		let name = NAMES[column];
		let count = self.cards[column].len();
		div()
			.flex()
			.flex_col()
			.flex_1()
			.min_h_0()
			.child(if over {
				format!("{name}: {count}, here")
			} else {
				format!("{name}: {count}")
			})
			.child(
				div()
					.flex()
					.flex_col()
					.flex_1()
					.min_h_0()
					.when(over, |cards| cards.bg(rgb(0xe3_edfb)))
					.test_tag(name)
					.on_layout_in_window(laid_out)
					.child(cards),
			)
	}
}

fn index_at(down: Pixels) -> usize {
	#[expect(
		clippy::cast_possible_truncation,
		clippy::cast_sign_loss,
		reason = "a place down a column of a few cards is a small number that is not negative"
	)]
	let index = (down / px(CARD_HEIGHT)) as usize;
	index
}

fn face(card: usize) -> Div {
	div()
		.flex()
		.items_center()
		.justify_between()
		.h(px(CARD_HEIGHT))
		.px_2()
		.bg(rgb(0xff_f3c4))
		.border_1()
		.border_color(rgb(0xd8_c98a))
		.child(format!("Card {card}"))
}

impl Render for Board {
	fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let to_do = cx.processor(|board: &mut Self, index: usize, _, cx| -> AnyElement {
			let card = board.cards[0][index];
			div()
				.flex()
				.items_center()
				.child(div().w(GUTTER).child(format!("#{card}")))
				.child(board.card(card, cx))
				.into_any_element()
		});
		let reorder = cx.listener(|board: &mut Self, event: &ReorderEvent, _, cx| {
			let card = board.cards[0].remove(event.from);
			board.cards[0].insert(event.to, card);
			board.last = format!("Reordered Card {card}");
			cx.notify();
		});
		let reset = cx.listener(|board: &mut Self, _, _, cx| {
			*board = Self {
				columns: board.columns,
				..Self::new(cx)
			};
			cx.notify();
		});
		let list = list(self.list.clone(), to_do)
			.on_reorder(reorder)
			.flex_1()
			.min_h_0();
		let done: Vec<_> = self.cards[1]
			.iter()
			.map(|&card| div().flex().flex_none().child(self.card(card, cx)))
			.collect();
		let page = div()
			.id("done")
			.flex()
			.flex_col()
			.flex_1()
			.min_h_0()
			.overflow_y_scroll()
			.track_scroll(&self.page)
			.children(done);
		div()
			.relative()
			.flex()
			.flex_col()
			.size_full()
			.safe_area_padding()
			.bg(white())
			.child(div().id("status").on_click(reset).child(self.last.clone()))
			.child(
				div()
					.flex()
					.flex_1()
					.min_h_0()
					.gap_2()
					.child(self.column(0, list, cx))
					.child(self.column(1, page, cx)),
			)
			.children(self.held.as_ref().map(|held| self.floating(held)))
	}
}

/// Opens the app's window, with [`CARDS`] cards in each column.
///
/// # Errors
///
/// Returns an error if the app already has a window.
pub fn open(cx: &mut App) -> Result<WindowHandle<Board>> {
	cx.open_window(WindowOptions::default(), |_, cx| cx.new(Board::new))
}
