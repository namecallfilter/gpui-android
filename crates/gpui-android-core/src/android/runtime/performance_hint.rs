use std::ffi::{CStr, c_int, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::Duration;
use std::{io, mem};

/// `ANDROID_PRIORITY_DISPLAY` from Android's `Process.THREAD_PRIORITY_DISPLAY`.
const ANDROID_PRIORITY_DISPLAY: c_int = -4;

/// Fallback display refresh period (60 Hz) used until a view reports its display's refresh rate.
pub(super) const DEFAULT_FRAME_PERIOD_NANOS: i64 = 1_000_000_000 / 60;

#[repr(C)]
struct APerformanceHintManager {
	_private: [u8; 0],
}

#[repr(C)]
struct APerformanceHintSession {
	_private: [u8; 0],
}

type GetManagerFn = unsafe extern "C" fn() -> *mut APerformanceHintManager;
type CreateSessionFn = unsafe extern "C" fn(
	manager: *mut APerformanceHintManager,
	thread_ids: *const i32,
	size: usize,
	initial_target_work_duration_nanos: i64,
) -> *mut APerformanceHintSession;
type UpdateTargetWorkDurationFn = unsafe extern "C" fn(
	session: *mut APerformanceHintSession,
	target_duration_nanos: i64,
) -> c_int;
type ReportActualWorkDurationFn = unsafe extern "C" fn(
	session: *mut APerformanceHintSession,
	actual_duration_nanos: i64,
) -> c_int;
type CloseSessionFn = unsafe extern "C" fn(session: *mut APerformanceHintSession);

struct AdpfApi {
	get_manager: GetManagerFn,
	create_session: CreateSessionFn,
	update_target_work_duration: UpdateTargetWorkDurationFn,
	report_actual_work_duration: ReportActualWorkDurationFn,
	close_session: CloseSessionFn,
}

impl AdpfApi {
	fn load() -> Option<&'static Self> {
		static API: OnceLock<Option<AdpfApi>> = OnceLock::new();
		API.get_or_init(|| {
			// SAFETY: `libandroid.so` is a standard Android system library already linked into the
			// process, and the name is a valid NUL-terminated C string.
			let handle = unsafe {
				libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL)
			};
			if handle.is_null() {
				return None;
			}
			let lookup = |name: &'static CStr| -> Option<*mut c_void> {
				// SAFETY: `handle` is a non-null handle returned by `dlopen` and `name` is a
				// valid NUL-terminated C string.
				let ptr = unsafe { libc::dlsym(handle, name.as_ptr()) };
				(!ptr.is_null()).then_some(ptr)
			};
			let loaded = (|| {
				let get_manager = lookup(c"APerformanceHint_getManager")?;
				let create_session = lookup(c"APerformanceHint_createSession")?;
				let update_target_work_duration =
					lookup(c"APerformanceHint_updateTargetWorkDuration")?;
				let report_actual_work_duration =
					lookup(c"APerformanceHint_reportActualWorkDuration")?;
				let close_session = lookup(c"APerformanceHint_closeSession")?;
				// SAFETY: Each symbol is resolved from Android's `libandroid.so` and its type
				// matches the frozen NDK ABI in `<android/performance_hint.h>`.
				unsafe {
					Some(Self {
						get_manager: mem::transmute::<*mut c_void, GetManagerFn>(get_manager),
						create_session: mem::transmute::<*mut c_void, CreateSessionFn>(
							create_session,
						),
						update_target_work_duration: mem::transmute::<
							*mut c_void,
							UpdateTargetWorkDurationFn,
						>(
							update_target_work_duration
						),
						report_actual_work_duration: mem::transmute::<
							*mut c_void,
							ReportActualWorkDurationFn,
						>(
							report_actual_work_duration
						),
						close_session: mem::transmute::<*mut c_void, CloseSessionFn>(close_session),
					})
				}
			})();
			if loaded.is_none() {
				// SAFETY: `handle` came from `dlopen` above and no pointers from it are retained.
				unsafe {
					libc::dlclose(handle);
				}
			}
			loaded
		})
		.as_ref()
	}
}

/// Elevates the calling thread to `ANDROID_PRIORITY_DISPLAY` (`nice = -4`) so `gpui-app` is not
/// preempted by background worker threads.
pub(super) fn set_display_priority() {
	// SAFETY: On Linux/Android, `setpriority(PRIO_PROCESS, 0, prio)` sets only the calling
	// thread's nice value and dereferences no pointers.
	if unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, ANDROID_PRIORITY_DISPLAY) } != 0 {
		let error = io::Error::last_os_error();
		log::debug!("could not set gpui-app thread priority: {error}");
	}
}

/// An Android ADPF performance hint session bound to the thread that created it.
///
/// `APerformanceHintSession` methods are not thread-safe; `NonNull` keeps this `!Send` and `!Sync`.
pub(super) struct PerformanceHintSession {
	api: &'static AdpfApi,
	session: NonNull<APerformanceHintSession>,
	target_nanos: i64,
}

impl PerformanceHintSession {
	/// Creates an ADPF hint session for the calling thread against `target_nanos`, or returns
	/// `None` when the device does not expose or support ADPF hint sessions.
	pub(super) fn for_current_thread(target_nanos: i64) -> Option<Self> {
		let api = AdpfApi::load()?;
		let target_nanos = if target_nanos > 0 {
			target_nanos
		} else {
			DEFAULT_FRAME_PERIOD_NANOS
		};
		// SAFETY: `api.get_manager` is resolved from `libandroid.so` and takes no arguments.
		let manager = unsafe { (api.get_manager)() };
		if manager.is_null() {
			return None;
		}
		// SAFETY: `gettid` has no preconditions and returns the calling thread's Linux tid.
		let tid: i32 = unsafe { libc::gettid() };
		// SAFETY: `manager` is non-null, `&tid` points to 1 valid `i32` belonging to this process,
		// and `target_nanos` is strictly positive.
		let session = unsafe { (api.create_session)(manager, &raw const tid, 1, target_nanos) };
		let session = NonNull::new(session)?;
		Some(Self {
			api,
			session,
			target_nanos,
		})
	}

	/// Reports the actual render duration for a frame against the current display refresh period.
	pub(super) fn report(&mut self, duration: Duration, target_nanos: i64) {
		if target_nanos > 0 && target_nanos != self.target_nanos {
			// SAFETY: `self.session` is live and `target_nanos` is strictly positive.
			let status = unsafe {
				(self.api.update_target_work_duration)(self.session.as_ptr(), target_nanos)
			};
			if status == 0 {
				self.target_nanos = target_nanos;
			}
		}
		let actual_nanos = i64::try_from(duration.as_nanos())
			.unwrap_or(i64::MAX)
			.max(1);
		// SAFETY: `self.session` is live and `actual_nanos` is strictly positive.
		unsafe {
			(self.api.report_actual_work_duration)(self.session.as_ptr(), actual_nanos);
		}
	}
}

impl Drop for PerformanceHintSession {
	fn drop(&mut self) {
		// SAFETY: `self.session` was returned by `APerformanceHint_createSession` and is closed
		// once here.
		unsafe {
			(self.api.close_session)(self.session.as_ptr());
		}
	}
}
