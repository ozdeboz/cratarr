//! What a request or a job holds in memory, counted as the allocator gives and takes back (0.20.2). The container's own figure says
//! that memory jumped, never whose it was; with it a jump, the minute's line, a slow answer and a job's end say who held how much.
//!
//! The server's binary names [`Counted`] its allocator. A work is counted where it runs: at each poll of its future ([`counted`]) and
//! on the blocking threads it hands work to (`run::spawn_blocking` takes [`current`] along).
//!
//! Not in it: SQLite's own memory (C's allocator; `memwatch` says it as `sqlite`), what the allocator keeps of what was let go, and
//! what a task spawned beside the work takes (`run::spawn`). What one work takes and another lets go stays the first one's.

use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::task::{Context, Poll};

/// How much a thread takes or lets go before it says so to its work: a few hundred small allocations write to no shared memory.
const TOLD_EVERY: isize = 256 << 10;

/// The works being counted, those ended among them until the next one begins.
static LIVE: Mutex<Vec<Weak<Held>>> = Mutex::new(Vec::new());

/// What one work holds and the most it has held, in bytes, within `TOLD_EVERY` a thread.
#[derive(Debug)]
pub struct Held {
    name: String,
    now: AtomicI64,
    most: AtomicI64,
}

impl Held {
    /// A work to be counted, by the name it goes by in the log (a route, a job's kind: never a title or a file).
    pub fn named(name: impl Into<String>) -> Arc<Held> {
        let held = Arc::new(Held { name: name.into(), now: AtomicI64::new(0), most: AtomicI64::new(0) });
        let mut live = LIVE.lock().unwrap_or_else(|p| p.into_inner());
        live.retain(|h| h.strong_count() > 0);
        live.push(Arc::downgrade(&held));
        held
    }

    fn add(&self, bytes: isize) {
        let now = self.now.fetch_add(bytes as i64, Ordering::Relaxed) + bytes as i64;
        self.most.fetch_max(now, Ordering::Relaxed);
    }

    /// What it holds now (MB); none where it let go more than it took.
    pub fn now_mb(&self) -> u64 {
        u64::try_from(self.now.load(Ordering::Relaxed)).unwrap_or(0) >> 20
    }

    /// The most it has held at once (MB).
    pub fn most_mb(&self) -> u64 {
        u64::try_from(self.most.load(Ordering::Relaxed)).unwrap_or(0) >> 20
    }
}

/// The `n` works that hold most now, each a megabyte at least, the most first: "POST /api/filter 45 MB, library build 38 MB".
pub fn holding(n: usize) -> String {
    let live: Vec<Arc<Held>> = LIVE.lock().unwrap_or_else(|p| p.into_inner()).iter().filter_map(Weak::upgrade).collect();
    let mut now: Vec<(u64, &str)> = live.iter().map(|h| (h.now_mb(), h.name.as_str())).filter(|(mb, _)| *mb > 0).collect();
    now.sort_by(|a, b| b.cmp(a));
    now.iter().take(n).map(|(mb, name)| format!("{name} {mb} MB")).collect::<Vec<_>>().join(", ")
}

/// Whom this thread counts to, and what it has not told them yet.
#[derive(Clone, Copy)]
struct Here {
    to: *const Held,
    untold: isize,
}

thread_local! {
    static HERE: Cell<Here> = const { Cell::new(Here { to: std::ptr::null(), untold: 0 }) };
}

/// This thread counting to a work, until dropped; then to whom it counted before.
struct On {
    held: Arc<Held>,
    before: Here,
}

impl On {
    fn new(held: Arc<Held>) -> On {
        let before = HERE.replace(Here { to: Arc::as_ptr(&held), untold: 0 });
        On { held, before }
    }
}

impl Drop for On {
    fn drop(&mut self) {
        self.held.add(HERE.replace(self.before).untold);
    }
}

/// The work this thread counts to, where it counts.
pub fn current() -> Option<Arc<Held>> {
    let to = HERE.get().to;
    if to.is_null() {
        return None;
    }
    // SAFETY: `to` came from `Arc::as_ptr` of the `Arc` this thread's `On` holds for as long as it is set, so it is alive; the count
    // added here is the one the new `Arc` gives back.
    Some(unsafe {
        Arc::increment_strong_count(to);
        Arc::from_raw(to)
    })
}

/// `f` on this thread, counted to `held`; as it is where there is none.
pub fn on<R>(held: Option<Arc<Held>>, f: impl FnOnce() -> R) -> R {
    let _on = held.map(On::new);
    f()
}

/// `f`, what it takes and lets go in its polls counted to `held`, and in the blocking work it hands on.
pub async fn counted<F: Future>(held: Arc<Held>, f: F) -> F::Output {
    Counting { inner: Box::pin(f), held }.await
}

struct Counting<F: Future> {
    inner: Pin<Box<F>>,
    held: Arc<Held>,
}

impl<F: Future> Future for Counting<F> {
    type Output = F::Output;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<F::Output> {
        let _on = On::new(self.held.clone());
        self.inner.as_mut().poll(cx)
    }
}

/// An allocator, what it gives and takes back counted to the work the thread is at. No allocation in it: it runs inside every one.
pub struct Counted<A>(pub A);

fn count(bytes: isize) {
    // A thread on its way out has let its own go: nothing to count then.
    let _ = HERE.try_with(|cell| {
        let mut here = cell.get();
        if here.to.is_null() {
            return;
        }
        here.untold += bytes;
        if here.untold.abs() >= TOLD_EVERY {
            // SAFETY: this thread's `On` holds the `Arc` that `to` points into for as long as it is set.
            unsafe { &*here.to }.add(here.untold);
            here.untold = 0;
        }
        cell.set(here);
    });
}

// SAFETY: every call is the inner allocator's own, with what it was given.
unsafe impl<A: GlobalAlloc> GlobalAlloc for Counted<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { self.0.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { self.0.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count(size as isize - layout.size() as isize);
        unsafe { self.0.realloc(at, layout, size) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { self.0.dealloc(at, layout) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: usize = 1 << 20;
    /// Beside whole megabytes, so the small things a task takes and lets go never tip one over.
    const HALF: usize = MB / 2;

    /// What a request holds is counted on its worker and on the blocking thread it hands work to; what it let go is off it, and the
    /// most stays said. What runs beside it is not in it.
    #[tokio::test]
    async fn a_works_memory_is_counted_wherever_it_runs() {
        let held = Held::named("a test's request");
        let kept = counted(held.clone(), async {
            let here = vec![1u8; 3 * MB + HALF];
            let there = crate::run::spawn_blocking(|| {
                drop(vec![1u8; 9 * MB]);
                vec![1u8; 5 * MB]
            })
            .await
            .unwrap();
            (here, there)
        })
        .await;
        let beside = vec![1u8; 20 * MB];
        assert_eq!((held.now_mb(), held.most_mb()), (8, 12), "what it keeps, and the most it held");
        assert!(holding(50).contains("a test's request 8 MB"), "{}", holding(50));
        drop((kept, beside));
        assert_eq!(held.now_mb(), 8, "let go by another: still its own");
        drop(held);
        assert!(!holding(50).contains("a test's request"), "gone with it");
    }

    /// One work inside another on one thread: each its own, and the outer goes on where it was. Ended by a panic too.
    #[test]
    fn a_work_within_another_counts_its_own() {
        let (outer, inner) = (Held::named("a test's outer"), Held::named("a test's inner"));
        on(Some(outer.clone()), || {
            let first = vec![1u8; 2 * MB + HALF];
            let within = on(Some(inner.clone()), || vec![1u8; 6 * MB + HALF]);
            let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| on(Some(inner.clone()), || std::panic::resume_unwind(Box::new("stopped")))));
            assert!(stopped.is_err());
            assert_eq!(current().map(|h| h.name.clone()), Some("a test's outer".into()), "the outer again");
            std::mem::forget((first, within, vec![1u8; 2 * MB]));
        });
        assert!(current().is_none(), "and none after it");
        assert_eq!((outer.now_mb(), inner.now_mb()), (4, 6));
    }

    /// A list grown in place is counted by what it grew, not twice.
    #[test]
    fn a_grown_list_counts_what_it_holds() {
        let held = Held::named("a test's list");
        let list = on(Some(held.clone()), || {
            let mut list: Vec<u8> = Vec::with_capacity(4 * MB);
            list.extend(std::iter::repeat_n(1, 4 * MB));
            list.reserve_exact(3 * MB + HALF);
            list
        });
        assert_eq!((held.now_mb(), held.most_mb()), (7, 7), "{} B", list.capacity());
    }
}
