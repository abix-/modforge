//! Shared DRY allocation counter harness for `modforge` integration tests.
//!
//! Each test binary that asserts zero allocations installs the allocator once:
//!   #[global_allocator]
//!   static GLOBAL: common::CountingAlloc = common::CountingAlloc;
//! and runs with `-- --test-threads=1` so sibling tests do not perturb `ALLOC_COUNT`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

// SAFETY: CountingAlloc delegates all allocation, deallocation, and reallocation
// calls directly to `std::alloc::System` without altering pointer or layout invariants.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegates directly to std::alloc::System with identical layout invariants.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: delegates directly to std::alloc::System with identical pointer/layout invariants.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        // SAFETY: delegates directly to std::alloc::System with identical pointer/layout invariants.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[inline]
pub fn alloc_count() -> usize {
    ALLOC_COUNT.load(Ordering::Relaxed)
}

/// Assert that executing `f` performs strictly zero heap allocations.
pub fn assert_zero_allocs<R>(label: &str, f: impl FnOnce() -> R) -> R {
    let before = alloc_count();
    let res = f();
    let delta = alloc_count() - before;
    assert_eq!(
        delta, 0,
        "ALLOC REGRESSION [{label}]: expected 0 heap allocations, observed {delta}"
    );
    res
}
