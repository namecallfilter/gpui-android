use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How many turns the app ran and how long they took since the host last took them. The app thread adds to it, and
/// the host's performance overlay takes from it on the main thread.
#[derive(Debug, Default)]
pub(super) struct TurnTimes {
	count: AtomicU64,
	total: AtomicU64,
	longest: AtomicU64,
}

impl TurnTimes {
	pub(super) fn add(&self, took: Duration) {
		let nanos = u64::try_from(took.as_nanos()).expect("a turn takes less than 584 years");
		self.count.fetch_add(1, Ordering::Relaxed);
		self.total.fetch_add(nanos, Ordering::Relaxed);
		self.longest.fetch_max(nanos, Ordering::Relaxed);
	}

	/// Returns how many turns there were, how long they took together and how long the longest took, in nanoseconds,
	/// and starts again from none. A turn that ends meanwhile can count in this and the next.
	pub(super) fn take(&self) -> [i64; 3] {
		[&self.count, &self.total, &self.longest]
			.map(|times| times.swap(0, Ordering::Relaxed).cast_signed())
	}
}
