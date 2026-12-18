// `AnyView`'s name, conversions and public methods are adapted from gpui 0.3.0, `src/view.rs`. How a
// view is rendered and kept is written for this engine.

use std::any::{TypeId, type_name};

use crate::element::ElementKind;
use crate::element::seal::Sealed;
use crate::{AnyElement, AnyEntity, App, Element, Entity, EntityId, IntoElement, Render, Window};

/// A dynamically-typed handle to a view, which can be downcast to a [Entity] for a specific type.
///
/// As an element it shows what the view renders, which takes the view's place in the tree. A
/// view that keeps its place is rendered again only when its entity notifies, when an entity
/// that its last render read or updated notifies, when what it takes from the elements around it
/// changes, which is the text style it inherits, the group that Android presses or focuses its
/// elements with, and whether an element around it takes long presses, or when focus or the
/// window's activation changes and its last render asked about them. Until then it keeps what it
/// shows, and the views around it are rendered without it. GPUI renders a view on every frame
/// unless it is given to `AnyView::cached`, which this type does not have.
#[derive(Clone, Debug)]
pub struct AnyView {
	pub(crate) entity: AnyEntity,
	render: fn(EntityId, &mut Window, &mut App) -> AnyElement,
	/// The name of the view's type.
	pub(crate) type_name: &'static str,
}

impl AnyView {
	/// Convert this to a [Entity] of a specific type.
	///
	/// # Errors
	///
	/// If this handle does not contain a view of the specified type, returns itself in an `Err`
	/// variant.
	pub fn downcast<T: 'static>(self) -> Result<Entity<T>, Self> {
		let Self {
			entity,
			render,
			type_name,
		} = self;
		entity.downcast().map_err(|entity| Self {
			entity,
			render,
			type_name,
		})
	}

	/// Gets the [`TypeId`] of the underlying view.
	#[must_use]
	pub fn entity_type(&self) -> TypeId {
		self.entity.entity_type()
	}

	/// Gets the entity id of this handle.
	#[must_use]
	pub fn entity_id(&self) -> EntityId {
		self.entity.entity_id()
	}

	/// Calls the view's [`Render::render`].
	///
	/// # Panics
	///
	/// Panics if the view is already being updated.
	pub(crate) fn render(&self, window: &mut Window, cx: &mut App) -> AnyElement {
		(self.render)(self.entity_id(), window, cx)
	}
}

impl<V: Render> From<Entity<V>> for AnyView {
	fn from(entity: Entity<V>) -> Self {
		Self {
			entity: entity.into_any(),
			render: render_view::<V>,
			type_name: type_name::<V>(),
		}
	}
}

impl PartialEq for AnyView {
	fn eq(&self, other: &Self) -> bool {
		self.entity == other.entity
	}
}

impl Eq for AnyView {}

impl Sealed for AnyView {}

impl Element for AnyView {
	fn into_any(self) -> AnyElement {
		AnyElement(ElementKind::View(self))
	}
}

impl<V: Render> Sealed for Entity<V> {}

impl<V: Render> Element for Entity<V> {
	fn into_any(self) -> AnyElement {
		AnyView::from(self).into_any()
	}
}

fn render_view<V: Render>(entity_id: EntityId, window: &mut Window, cx: &mut App) -> AnyElement {
	cx.update_leased(entity_id, |view: &mut V, cx| {
		view.render(window, cx).into_any_element()
	})
}
