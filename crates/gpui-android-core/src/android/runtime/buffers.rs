use std::sync::Arc;
use std::{ptr, slice};

use jni::Env;
use jni::errors::Result;
use jni::objects::{Global, JByteBuffer};
use parking_lot::Mutex;

const INITIAL_BATCH_CAPACITY: usize = 16 * 1024;

/// A JVM `DirectByteBuffer` pinned on the main thread for zero-copy frame or layout-result writes.
pub(super) struct DirectBuffer {
	// Keeps the JVM `DirectByteBuffer` alive so `ptr` stays valid until replaced or detached.
	_java: Global<JByteBuffer<'static>>,
	ptr: *mut u8,
	len: usize,
}

impl DirectBuffer {
	pub(super) fn from_java(env: &Env<'_>, buffer: &JByteBuffer<'_>) -> Result<Self> {
		let ptr = env.get_direct_buffer_address(buffer)?;
		let len = env.get_direct_buffer_capacity(buffer)?;
		let java = env.new_global_ref(buffer)?;
		Ok(Self {
			_java: java,
			ptr,
			len,
		})
	}

	pub(super) fn len(&self) -> usize {
		self.len
	}

	pub(super) fn write_bytes(&mut self, offset: usize, src: &[u8]) {
		let end = offset
			.checked_add(src.len())
			.expect("buffer write offset overflows usize");
		assert!(
			end <= self.len,
			"direct buffer write of {} bytes at {offset} exceeds capacity {}",
			src.len(),
			self.len
		);
		if src.is_empty() {
			return;
		}
		// SAFETY: `self._java` keeps the direct buffer alive on the main thread, `end <= self.len`,
		// and `src` is a separate Rust slice that cannot overlap JVM direct memory.
		unsafe {
			ptr::copy_nonoverlapping(src.as_ptr(), self.ptr.add(offset), src.len());
		}
	}

	pub(super) fn write_i32_le(&mut self, offset: usize, value: i32) {
		self.write_bytes(offset, &value.to_le_bytes());
	}

	pub(super) fn write_frame(&mut self, float_index: usize, frame: [f32; 4]) {
		let offset = float_index
			.checked_mul(size_of::<f32>())
			.expect("frame index overflows usize");
		let end = offset
			.checked_add(size_of::<[f32; 4]>())
			.expect("frame write end overflows usize");
		assert!(
			end <= self.len,
			"direct frames buffer of {} bytes too small for float index {float_index}",
			self.len
		);
		// SAFETY: `self._java` keeps the direct buffer alive on the main thread, `end <= self.len`,
		// and copying bytes avoids any alignment requirement on `self.ptr` while preserving native
		// endianness matching Kotlin's `ByteOrder.nativeOrder().asFloatBuffer()`.
		unsafe {
			ptr::copy_nonoverlapping(
				frame.as_ptr().cast::<u8>(),
				self.ptr.add(offset),
				size_of::<[f32; 4]>(),
			);
		}
	}
}

/// One pooled JVM `DirectByteBuffer` shared between the app thread (writer) and main thread
/// (reader), handed off exclusively via [`BatchPool`].
pub(super) struct BatchBuffer {
	java: Global<JByteBuffer<'static>>,
	ptr: *mut u8,
	capacity: usize,
}

// SAFETY: `Global<JByteBuffer>` is thread-safe (`Send + Sync`), and `ptr..ptr+capacity` is only
// written by the app thread while checked out before `Handler.post`, then read on the main thread
// until returned to `BatchPool` under its mutex.
unsafe impl Send for BatchBuffer {}
// SAFETY: See `Send` impl; no thread mutates a checked-out buffer while another thread reads it.
unsafe impl Sync for BatchBuffer {}

impl BatchBuffer {
	pub(super) fn from_java(env: &Env<'_>, buffer: &JByteBuffer<'_>) -> Result<Self> {
		let ptr = env.get_direct_buffer_address(buffer)?;
		let capacity = env.get_direct_buffer_capacity(buffer)?;
		let java = env.new_global_ref(buffer)?;
		Ok(Self {
			java,
			ptr,
			capacity,
		})
	}

	pub(super) fn java(&self) -> &Global<JByteBuffer<'static>> {
		&self.java
	}
}

/// Reusable pool of JVM `DirectByteBuffer`s carrying wire batches from `gpui-app` to the Android
/// main thread without per-batch `ByteArray` allocations or double copies.
#[derive(Default)]
pub(super) struct BatchPool {
	state: Mutex<PoolState>,
}

#[derive(Default)]
struct PoolState {
	slots: Vec<PoolSlot>,
	free: Vec<usize>,
}

struct PoolSlot {
	buffer: Arc<BatchBuffer>,
	in_use: bool,
}

impl BatchPool {
	/// Checks out a direct buffer with at least `bytes.len()` capacity, copies `bytes` into it, and
	/// returns its slot index and JVM buffer reference.
	pub(super) fn checkout(
		&self, bytes: &[u8], allocate: impl FnOnce(usize) -> Result<BatchBuffer>,
	) -> Result<(usize, Arc<BatchBuffer>)> {
		let popped = {
			let mut state = self.state.lock();
			state.free.pop().map(|index| {
				let buf = Arc::clone(&state.slots[index].buffer);
				let fits = buf.capacity >= bytes.len();
				if fits {
					state.slots[index].in_use = true;
				}
				(index, fits.then_some(buf))
			})
		};

		let (index, buffer) = match popped {
			Some((index, Some(buffer))) => (index, buffer),
			other => {
				let capacity = bytes
					.len()
					.checked_next_power_of_two()
					.unwrap_or(bytes.len())
					.max(INITIAL_BATCH_CAPACITY);
				let allocated = match allocate(capacity) {
					Ok(buffer) => Arc::new(buffer),
					Err(error) => {
						if let Some((index, None)) = other {
							self.state.lock().free.push(index);
						}
						return Err(error);
					}
				};
				let mut state = self.state.lock();
				if let Some((index, None)) = other {
					state.slots[index] = PoolSlot {
						buffer: Arc::clone(&allocated),
						in_use: true,
					};
					(index, allocated)
				} else {
					let index = state.slots.len();
					state.slots.push(PoolSlot {
						buffer: Arc::clone(&allocated),
						in_use: true,
					});
					(index, allocated)
				}
			}
		};

		if !bytes.is_empty() {
			// SAFETY: `index` is checked out exclusively to this caller until submitted, and
			// `bytes.len() <= buffer.capacity`.
			unsafe {
				ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.ptr, bytes.len());
			}
		}
		Ok((index, buffer))
	}

	/// Borrows the checked-out batch bytes in `slot` on the main thread without copying.
	pub(super) fn with_checked_out<R>(
		&self, slot: usize, len: usize, read: impl FnOnce(&[u8]) -> R,
	) -> R {
		let buffer = {
			let state = self.state.lock();
			let entry = &state.slots[slot];
			assert!(
				entry.in_use,
				"batch slot {slot} was read while not checked out"
			);
			Arc::clone(&entry.buffer)
		};
		assert!(
			len <= buffer.capacity,
			"batch length {len} exceeds direct buffer capacity {}",
			buffer.capacity
		);
		// SAFETY: The slot stays checked out for exclusive main-thread reading until `release` is
		// called after both `native_apply` and Kotlin's view pass finish reading it.
		let bytes = unsafe { slice::from_raw_parts(buffer.ptr, len) };
		read(bytes)
	}

	/// Returns `slot` to the free list after the main thread has finished reading it.
	pub(super) fn release(&self, slot: usize) {
		let mut state = self.state.lock();
		let entry = &mut state.slots[slot];
		assert!(
			entry.in_use,
			"batch slot {slot} was released while not checked out"
		);
		entry.in_use = false;
		state.free.push(slot);
	}
}
