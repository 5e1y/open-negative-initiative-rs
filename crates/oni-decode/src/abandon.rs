//! A decode another thread calls off: LibRaw stops at its next step and nothing it made is kept.

use std::cell::RefCell;
use std::os::raw::c_int;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

/// One flag shared by the decodes it watches and the thread that may call them off.
#[derive(Clone, Default, Debug)]
pub struct Abandon(Arc<AtomicI32>);

impl Abandon {
    pub fn abandon(&self) {
        self.0.store(1, Ordering::Relaxed);
    }

    pub fn abandoned(&self) -> bool {
        self.0.load(Ordering::Relaxed) != 0
    }

    /// Whether `other` is this very flag.
    pub fn same(&self, other: &Abandon) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn as_ptr(&self) -> *const c_int {
        self.0.as_ptr()
    }
}

thread_local! {
    static WATCHED: RefCell<Option<Abandon>> = const { RefCell::new(None) };
}

/// The calling thread's decodes from now on are called off by `flag`; `None` lets them run to their end.
pub fn watched_by(flag: Option<Abandon>) {
    WATCHED.with(|w| *w.borrow_mut() = flag);
}

/// The flag the calling thread's decodes are called off by, if any.
pub fn watching() -> Option<Abandon> {
    WATCHED.with(|w| w.borrow().clone())
}
