// Adapted from gpui 0.3.0, `src/app/entity_map.rs`.

use std::any::{Any, TypeId, type_name};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt::{self, Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::panic::Location;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::{Arc, Weak};
use std::{mem, ptr};

use derive_more::{Deref, DerefMut};
use gpui_util::collections::FxHashSet;
use parking_lot::{RwLock, RwLockUpgradableReadGuard};
use slotmap::{KeyData, SecondaryMap, SlotMap, new_key_type};

use crate::{App, AppContext, Context, VisualContext, Window};

new_key_type! {
	/// A unique identifier for a entity across the application.
	pub struct EntityId;
}

impl From<u64> for EntityId {
	fn from(value: u64) -> Self {
		Self(KeyData::from_ffi(value))
	}
}

impl EntityId {
	/// Converts this entity id to a [`u64`].
	#[must_use]
	pub fn as_u64(self) -> u64 {
		self.0.as_ffi()
	}
}

impl Display for EntityId {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.as_u64())
	}
}

pub(crate) struct EntityMap {
	entities: SecondaryMap<EntityId, Box<dyn Any>>,
	/// One record for each view that is being rendered, the innermost last: the entities read or
	/// updated since its render began, apart from those in the record of a view inside it.
	// In a `RefCell` because `read` is given the app by shared reference.
	accessed_entities: RefCell<Vec<Accessed>>,
	ref_counts: Arc<RwLock<EntityRefCounts>>,
}

/// The entities that code read or updated while a record of them was kept.
#[derive(Debug, Default)]
pub(crate) struct Accessed {
	/// The entities read or updated.
	pub(crate) entities: FxHashSet<EntityId>,
	/// The entities read, which updating an entity does not do.
	pub(crate) read: FxHashSet<EntityId>,
}

// Handles are `Send` and can be cloned and dropped on any thread, so the counts are shared and
// atomic. The entities themselves never leave the app's thread.
struct EntityRefCounts {
	counts: SlotMap<EntityId, AtomicUsize>,
	dropped_entity_ids: Vec<EntityId>,
}

impl EntityMap {
	pub(crate) fn new() -> Self {
		Self {
			entities: SecondaryMap::new(),
			accessed_entities: RefCell::new(Vec::new()),
			ref_counts: Arc::new(RwLock::new(EntityRefCounts {
				counts: SlotMap::with_key(),
				dropped_entity_ids: Vec::new(),
			})),
		}
	}

	/// Reserves an id and returns its first handle. The entity has no value until
	/// [`Self::insert`] gives it one.
	pub(crate) fn reserve<T: 'static>(&self) -> Entity<T> {
		let id = self.ref_counts.write().counts.insert(AtomicUsize::new(1));
		Entity::new(id, Arc::downgrade(&self.ref_counts))
	}

	/// Gives a value to an entity obtained by calling [`Self::reserve`].
	pub(crate) fn insert<T: 'static>(&mut self, handle: &Entity<T>, entity: T) {
		self.entities.insert(handle.entity_id, Box::new(entity));
	}

	/// Moves an entity out of the map. [`Self::end_lease`] returns it.
	///
	/// # Panics
	///
	/// Panics if the entity is already leased, or was reserved and has no value yet.
	#[track_caller]
	pub(crate) fn lease<T: 'static>(&mut self, entity_id: EntityId) -> Box<T> {
		if let Some(accessed) = self.accessed_entities.get_mut().last_mut() {
			accessed.entities.insert(entity_id);
		}
		self.entities
			.remove(entity_id)
			.unwrap_or_else(|| double_lease_panic::<T>("update"))
			.downcast()
			.expect("an entity's value has the type its handles name")
	}

	pub(crate) fn end_lease<T: 'static>(&mut self, entity_id: EntityId, entity: Box<T>) {
		self.entities.insert(entity_id, entity);
	}

	#[track_caller]
	pub(crate) fn read<T: 'static>(&self, entity: &Entity<T>) -> &T {
		if let Some(accessed) = self.accessed_entities.borrow_mut().last_mut() {
			accessed.entities.insert(entity.entity_id);
			accessed.read.insert(entity.entity_id);
		}
		self.read_untracked(entity)
	}

	/// Reads an entity without the render in progress counting it as read, for what the engine
	/// reads on its own behalf.
	#[track_caller]
	pub(crate) fn read_untracked<T: 'static>(&self, entity: &Entity<T>) -> &T {
		self.assert_valid_context(entity);
		self.entities
			.get(entity.entity_id)
			.and_then(|entity| entity.downcast_ref())
			.unwrap_or_else(|| double_lease_panic::<T>("read"))
	}

	/// Starts a record of the entities that are read or updated from here on. An entity goes to
	/// the record that was started last and is not yet taken.
	pub(crate) fn record_accessed(&mut self) {
		self.accessed_entities.get_mut().push(Accessed::default());
	}

	/// Ends the record that was started last and returns it.
	///
	/// # Panics
	///
	/// Panics if no record is being kept.
	pub(crate) fn take_accessed(&mut self) -> Accessed {
		self.accessed_entities
			.get_mut()
			.pop()
			.expect("a record is taken once, by the code that started it")
	}

	pub(crate) fn weak<T: 'static>(&self, entity_id: EntityId) -> WeakEntity<T> {
		WeakEntity {
			any_entity: AnyWeakEntity {
				entity_id,
				entity_type: TypeId::of::<T>(),
				ref_counts: Arc::downgrade(&self.ref_counts),
			},
			entity_type: PhantomData,
		}
	}

	pub(crate) fn assert_valid_context(&self, entity: &AnyEntity) {
		debug_assert!(
			ptr::eq(entity.ref_counts.as_ptr(), Arc::as_ptr(&self.ref_counts)),
			"used a entity with the wrong context"
		);
	}

	/// Takes the entities whose last handle is gone out of the map.
	pub(crate) fn take_dropped(&mut self) -> Vec<(EntityId, Box<dyn Any>)> {
		let mut ref_counts = self.ref_counts.write();
		let dropped_entity_ids = mem::take(&mut ref_counts.dropped_entity_ids);
		dropped_entity_ids
			.into_iter()
			.filter_map(|entity_id| {
				let count = ref_counts.counts.remove(entity_id);
				debug_assert_eq!(
					count.map(AtomicUsize::into_inner),
					Some(0),
					"dropped an entity that was referenced"
				);
				// An entity that was reserved may never have been given a value.
				Some((entity_id, self.entities.remove(entity_id)?))
			})
			.collect()
	}
}

#[track_caller]
fn double_lease_panic<T>(operation: &str) -> ! {
	panic!(
		"cannot {operation} {} while it is already being updated",
		type_name::<T>()
	)
}

/// A dynamically typed reference to a entity, which can be downcast into a `Entity<T>`.
pub struct AnyEntity {
	entity_id: EntityId,
	entity_type: TypeId,
	ref_counts: Weak<RwLock<EntityRefCounts>>,
}

impl AnyEntity {
	/// Returns the id associated with this entity.
	#[must_use]
	pub fn entity_id(&self) -> EntityId {
		self.entity_id
	}

	/// Returns the [`TypeId`] associated with this entity.
	#[must_use]
	pub fn entity_type(&self) -> TypeId {
		self.entity_type
	}

	/// Converts this entity handle into a weak variant, which does not prevent it from being
	/// released.
	#[must_use]
	pub fn downgrade(&self) -> AnyWeakEntity {
		AnyWeakEntity {
			entity_id: self.entity_id,
			entity_type: self.entity_type,
			ref_counts: Weak::clone(&self.ref_counts),
		}
	}

	/// Converts this entity handle into a strongly-typed entity handle of the given type.
	///
	/// # Errors
	///
	/// If this entity handle is not of the specified type, returns itself as an error variant.
	pub fn downcast<T: 'static>(self) -> Result<Entity<T>, AnyEntity> {
		if TypeId::of::<T>() == self.entity_type {
			Ok(Entity {
				any_entity: self,
				entity_type: PhantomData,
			})
		} else {
			Err(self)
		}
	}
}

impl Clone for AnyEntity {
	fn clone(&self) -> Self {
		if let Some(ref_counts) = self.ref_counts.upgrade() {
			let ref_counts = ref_counts.read();
			let count = ref_counts
				.counts
				.get(self.entity_id)
				.expect("detected over-release of a entity");
			let prev_count = count.fetch_add(1, SeqCst);
			assert_ne!(prev_count, 0, "Detected over-release of a entity.");
		}

		Self {
			entity_id: self.entity_id,
			entity_type: self.entity_type,
			ref_counts: Weak::clone(&self.ref_counts),
		}
	}
}

impl Drop for AnyEntity {
	fn drop(&mut self) {
		if let Some(ref_counts) = self.ref_counts.upgrade() {
			let ref_counts = ref_counts.upgradable_read();
			let count = ref_counts
				.counts
				.get(self.entity_id)
				.expect("detected over-release of a handle.");
			let prev_count = count.fetch_sub(1, SeqCst);
			assert_ne!(prev_count, 0, "Detected over-release of a entity.");
			if prev_count == 1 {
				// We were the last reference to this entity, so we can remove it.
				let mut ref_counts = RwLockUpgradableReadGuard::upgrade(ref_counts);
				ref_counts.dropped_entity_ids.push(self.entity_id);
			}
		}
	}
}

impl<T> From<Entity<T>> for AnyEntity {
	fn from(entity: Entity<T>) -> Self {
		entity.any_entity
	}
}

impl Hash for AnyEntity {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.entity_id.hash(state);
	}
}

impl PartialEq for AnyEntity {
	fn eq(&self, other: &Self) -> bool {
		self.entity_id == other.entity_id
	}
}

impl Eq for AnyEntity {}

impl Ord for AnyEntity {
	fn cmp(&self, other: &Self) -> Ordering {
		self.entity_id.cmp(&other.entity_id)
	}
}

impl PartialOrd for AnyEntity {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Debug for AnyEntity {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("AnyEntity")
			.field("entity_id", &self.entity_id.as_u64())
			.finish_non_exhaustive()
	}
}

/// A strong, well-typed reference to a struct which is managed
/// by GPUI.
#[derive(Deref, DerefMut)]
pub struct Entity<T> {
	#[deref]
	#[deref_mut]
	any_entity: AnyEntity,
	entity_type: PhantomData<fn(T) -> T>,
}

impl<T: 'static> Entity<T> {
	fn new(id: EntityId, ref_counts: Weak<RwLock<EntityRefCounts>>) -> Self {
		Self {
			any_entity: AnyEntity {
				entity_id: id,
				entity_type: TypeId::of::<T>(),
				ref_counts,
			},
			entity_type: PhantomData,
		}
	}

	/// Get the entity ID associated with this entity.
	#[must_use]
	pub fn entity_id(&self) -> EntityId {
		self.any_entity.entity_id
	}

	/// Downgrade this entity pointer to a non-retaining weak pointer.
	#[must_use]
	pub fn downgrade(&self) -> WeakEntity<T> {
		WeakEntity {
			any_entity: self.any_entity.downgrade(),
			entity_type: self.entity_type,
		}
	}

	/// Convert this into a dynamically typed entity.
	#[must_use]
	pub fn into_any(self) -> AnyEntity {
		self.any_entity
	}

	/// Grab a reference to this entity from the context.
	///
	/// # Panics
	///
	/// Panics if the entity is being updated, or is still being built by [`AppContext::new`].
	#[must_use]
	#[track_caller]
	pub fn read<'a>(&self, cx: &'a App) -> &'a T {
		cx.entities.read(self)
	}

	/// Read the entity referenced by this handle with the given function.
	pub fn read_with<R, C: AppContext>(&self, cx: &C, f: impl FnOnce(&T, &App) -> R) -> R {
		cx.read_entity(self, f)
	}

	/// Updates the entity referenced by this handle with the given function.
	#[track_caller]
	pub fn update<R, C: AppContext>(
		&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> R {
		cx.update_entity(self, update)
	}

	/// Replaces the entity referenced by this handle with the given value and notifies.
	#[track_caller]
	pub fn write<C: AppContext>(&self, cx: &mut C, value: T) {
		let location = Location::caller();
		self.update(cx, |entity, cx| {
			*entity = value;
			cx.notify_at(location);
		});
	}

	/// Updates the entity referenced by this handle with the given function if
	/// the referenced entity still exists, within a visual context that has a window.
	/// Returns an error if the window has been closed.
	#[track_caller]
	pub fn update_in<R, C: VisualContext>(
		&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
	) -> C::Result<R> {
		cx.update_window_entity(self, update)
	}
}

impl<T> Clone for Entity<T> {
	fn clone(&self) -> Self {
		Self {
			any_entity: self.any_entity.clone(),
			entity_type: self.entity_type,
		}
	}
}

impl<T> Debug for Entity<T> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("Entity")
			.field("entity_id", &self.any_entity.entity_id)
			.field("entity_type", &type_name::<T>())
			.finish()
	}
}

impl<T> Hash for Entity<T> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.any_entity.hash(state);
	}
}

impl<T> PartialEq for Entity<T> {
	fn eq(&self, other: &Self) -> bool {
		self.any_entity == other.any_entity
	}
}

impl<T> Eq for Entity<T> {}

impl<T> PartialEq<WeakEntity<T>> for Entity<T> {
	fn eq(&self, other: &WeakEntity<T>) -> bool {
		self.any_entity.entity_id() == other.entity_id()
	}
}

impl<T: 'static> Ord for Entity<T> {
	fn cmp(&self, other: &Self) -> Ordering {
		self.entity_id().cmp(&other.entity_id())
	}
}

impl<T: 'static> PartialOrd for Entity<T> {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

/// A type erased, weak reference to a entity.
#[derive(Clone)]
pub struct AnyWeakEntity {
	entity_id: EntityId,
	entity_type: TypeId,
	ref_counts: Weak<RwLock<EntityRefCounts>>,
}

impl AnyWeakEntity {
	/// Get the entity ID associated with this weak reference.
	#[must_use]
	pub fn entity_id(&self) -> EntityId {
		self.entity_id
	}

	/// Check if this weak handle can be upgraded, or if the entity has already been dropped.
	#[must_use]
	pub fn is_upgradable(&self) -> bool {
		let ref_count = self
			.ref_counts
			.upgrade()
			.and_then(|ref_counts| Some(ref_counts.read().counts.get(self.entity_id)?.load(SeqCst)))
			.unwrap_or(0);
		ref_count > 0
	}

	/// Upgrade this weak entity reference to a strong reference.
	#[must_use]
	pub fn upgrade(&self) -> Option<AnyEntity> {
		let ref_counts = self.ref_counts.upgrade()?;
		let ref_counts = ref_counts.read();
		let ref_count = ref_counts.counts.get(self.entity_id)?;
		// A count of zero means the id is in `dropped_entity_ids`, waiting to be released.
		ref_count
			.try_update(SeqCst, SeqCst, |count| (count != 0).then_some(count + 1))
			.ok()?;

		Some(AnyEntity {
			entity_id: self.entity_id,
			entity_type: self.entity_type,
			ref_counts: Weak::clone(&self.ref_counts),
		})
	}

	/// Creates a weak entity that can never be upgraded.
	#[must_use]
	pub fn new_invalid() -> Self {
		/// To hold the invariant that all ids are unique, and considering that slotmap
		/// increases their IDs from `0`, we can decrease ours from `u64::MAX` so these
		/// two will never conflict (u64 is way too large).
		static UNIQUE_NON_CONFLICTING_ID_GENERATOR: AtomicU64 = AtomicU64::new(u64::MAX);
		let entity_id = UNIQUE_NON_CONFLICTING_ID_GENERATOR.fetch_sub(1, SeqCst);

		Self {
			entity_id: entity_id.into(),
			entity_type: TypeId::of::<()>(),
			ref_counts: Weak::new(),
		}
	}
}

impl Debug for AnyWeakEntity {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("AnyWeakEntity")
			.field("entity_id", &self.entity_id)
			.field("entity_type", &self.entity_type)
			.finish_non_exhaustive()
	}
}

impl<T> From<WeakEntity<T>> for AnyWeakEntity {
	fn from(entity: WeakEntity<T>) -> Self {
		entity.any_entity
	}
}

impl Hash for AnyWeakEntity {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.entity_id.hash(state);
	}
}

impl PartialEq for AnyWeakEntity {
	fn eq(&self, other: &Self) -> bool {
		self.entity_id == other.entity_id
	}
}

impl Eq for AnyWeakEntity {}

impl Ord for AnyWeakEntity {
	fn cmp(&self, other: &Self) -> Ordering {
		self.entity_id.cmp(&other.entity_id)
	}
}

impl PartialOrd for AnyWeakEntity {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

/// A weak reference to a entity of the given type.
#[derive(Deref, DerefMut)]
pub struct WeakEntity<T> {
	#[deref]
	#[deref_mut]
	any_entity: AnyWeakEntity,
	entity_type: PhantomData<fn(T) -> T>,
}

impl<T> Debug for WeakEntity<T> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("WeakEntity")
			.field("entity_id", &self.any_entity.entity_id)
			.field("entity_type", &type_name::<T>())
			.finish()
	}
}

impl<T> Clone for WeakEntity<T> {
	fn clone(&self) -> Self {
		Self {
			any_entity: self.any_entity.clone(),
			entity_type: self.entity_type,
		}
	}
}

impl<T: 'static> WeakEntity<T> {
	/// Upgrade this weak entity reference into a strong entity reference.
	#[must_use]
	pub fn upgrade(&self) -> Option<Entity<T>> {
		Some(Entity {
			any_entity: self.any_entity.upgrade()?,
			entity_type: self.entity_type,
		})
	}

	/// Updates the entity referenced by this handle with the given function if
	/// the referenced entity still exists. Returns an error if the entity has
	/// been released.
	///
	/// # Errors
	///
	/// Fails if the entity has been released, as every entity is once the app is gone.
	///
	/// # Panics
	///
	/// Panics if the entity is already being updated, and where `cx` is an
	/// [`AsyncApp`](crate::AsyncApp), as [`AsyncApp::update`](crate::AsyncApp::update) does.
	pub fn update<C, R>(
		&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Context<T>) -> R,
	) -> anyhow::Result<R>
	where
		C: AppContext,
	{
		use anyhow::Context as _;

		let entity = self.upgrade().context("entity released")?;
		Ok(cx.update_entity(&entity, update))
	}

	/// Updates the entity referenced by this handle with the given function if
	/// the referenced entity still exists, within a visual context that has a window.
	/// Returns an error if the entity has been released.
	///
	/// The window is the entity's current one, which [`App::with_window`] says the meaning of.
	///
	/// # Errors
	///
	/// Fails if the entity has been released, or has no current window, which it no longer has once
	/// the app has removed it.
	///
	/// # Panics
	///
	/// Panics as [`update`](Self::update) does.
	pub fn update_in<C, R>(
		&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R,
	) -> anyhow::Result<R>
	where
		C: AppContext,
	{
		use anyhow::Context as _;

		let entity = self.upgrade().context("entity released")?;
		cx.with_window(entity.entity_id(), |window, cx| {
			entity.update(cx, |entity, cx| update(entity, window, cx))
		})
		.context("entity has no current window")
	}

	/// Reads the entity referenced by this handle with the given function if
	/// the referenced entity still exists. Returns an error if the entity has
	/// been released.
	///
	/// # Errors
	///
	/// Fails if the entity has been released, as every entity is once the app is gone.
	///
	/// # Panics
	///
	/// Panics if the entity is being updated, and where `cx` is an
	/// [`AsyncApp`](crate::AsyncApp), if the app is being updated.
	pub fn read_with<C, R>(&self, cx: &C, read: impl FnOnce(&T, &App) -> R) -> anyhow::Result<R>
	where
		C: AppContext,
	{
		use anyhow::Context as _;

		let entity = self.upgrade().context("entity released")?;
		Ok(cx.read_entity(&entity, read))
	}

	/// Create a new weak entity that can never be upgraded.
	#[must_use]
	pub fn new_invalid() -> Self {
		Self {
			any_entity: AnyWeakEntity::new_invalid(),
			entity_type: PhantomData,
		}
	}
}

impl<T> Hash for WeakEntity<T> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.any_entity.hash(state);
	}
}

impl<T> PartialEq for WeakEntity<T> {
	fn eq(&self, other: &Self) -> bool {
		self.any_entity == other.any_entity
	}
}

impl<T> Eq for WeakEntity<T> {}

impl<T> PartialEq<Entity<T>> for WeakEntity<T> {
	fn eq(&self, other: &Entity<T>) -> bool {
		self.entity_id() == other.any_entity.entity_id()
	}
}

impl<T: 'static> Ord for WeakEntity<T> {
	fn cmp(&self, other: &Self) -> Ordering {
		self.entity_id().cmp(&other.entity_id())
	}
}

impl<T: 'static> PartialOrd for WeakEntity<T> {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}
