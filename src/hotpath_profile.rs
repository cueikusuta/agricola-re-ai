//! Temporary profiling helpers (measurement branch only, never merged).
use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static EVENTS: RefCell<Vec<(&'static str, u64, u64)>> = const { RefCell::new(Vec::new()) };
}

pub fn record(label: &'static str, nanos: u64) {
    EVENTS.with(|events| {
        let mut guard = events.borrow_mut();
        if let Some(entry) = guard.iter_mut().find(|(name, _, _)| *name == label) {
            entry.1 += 1;
            entry.2 += nanos;
        } else {
            guard.push((label, 1, nanos));
        }
    });
}

pub struct Guard {
    label: &'static str,
    start: Instant,
}

impl Drop for Guard {
    fn drop(&mut self) {
        record(self.label, self.start.elapsed().as_nanos() as u64);
    }
}

pub fn guard(label: &'static str) -> Guard {
    Guard {
        label,
        start: Instant::now(),
    }
}

pub fn take() -> Vec<(&'static str, u64, u64)> {
    EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}
