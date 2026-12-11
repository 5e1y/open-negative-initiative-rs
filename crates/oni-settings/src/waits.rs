//! The interface thread's waits, named where they may happen and counted, in debug and test builds, under the flow running
//! on the thread `mark` names; empty in a release build. Every crate that waits on a disk reads this one, so it lives here.

#[cfg(debug_assertions)]
use std::cell::{Cell, RefCell};

/// What a wait on the marked thread does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Counted, read back by `hits` and `said`.
    Count,
    /// A panic naming the wait and its flow, so no new wait enters the interface thread once the list is empty.
    Strict,
}

/// A wait the marked thread made: its name, the flow it was made in, and how many times.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub flow: &'static str,
    pub wait: &'static str,
    pub count: usize,
}

/// The flow a wait is counted in where no `flow` is named.
#[cfg(debug_assertions)]
pub(crate) const UNNAMED: &str = "no flow named";

#[cfg(debug_assertions)]
thread_local! {
    /// How this thread treats its waits: none are seen but on the interface thread.
    static MARKED: Cell<Option<Mode>> = const { Cell::new(None) };
    static FLOW: Cell<&'static str> = const { Cell::new(UNNAMED) };
    /// The waits under way on this thread: a wait made inside another is the outer one's.
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    static HITS: RefCell<Vec<Hit>> = const { RefCell::new(Vec::new()) };
}

/// Marks the calling thread as the interface thread, its waits treated by `mode` from then on; marked again, the
/// mode changes and the counts stay.
pub fn mark(mode: Mode) {
    #[cfg(debug_assertions)]
    let _ = MARKED.try_with(|m| m.set(Some(mode)));
    #[cfg(not(debug_assertions))]
    let _ = mode;
}

/// A wait under way on the calling thread, until dropped.
#[must_use = "a wait lasts as long as its guard"]
pub struct Waiting {
    #[cfg(debug_assertions)]
    counted: bool,
}

/// The trap a function that may wait calls first: on the marked thread the wait `name` is counted under the flow
/// running, once whatever waits it makes inside, or panics in `Mode::Strict`. Elsewhere it does nothing.
pub fn wait(name: &'static str) -> Waiting {
    #[cfg(debug_assertions)]
    {
        let Some(mode) = MARKED.try_with(Cell::get).ok().flatten() else { return Waiting { counted: false } };
        if DEPTH.get() == 0 {
            let flow = FLOW.get();
            if mode == Mode::Strict {
                panic!("the interface thread waits on {name} in {flow}");
            }
            HITS.with_borrow_mut(|hits| match hits.iter_mut().find(|h| h.flow == flow && h.wait == name) {
                Some(hit) => hit.count += 1,
                None => hits.push(Hit { flow, wait: name, count: 1 }),
            });
        }
        DEPTH.set(DEPTH.get() + 1);
        Waiting { counted: true }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = name;
        Waiting {}
    }
}

#[cfg(debug_assertions)]
impl Drop for Waiting {
    fn drop(&mut self) {
        if self.counted {
            let _ = DEPTH.try_with(|d| d.set(d.get().saturating_sub(1)));
        }
    }
}

/// A flow named on the calling thread until dropped, the one named before it then named again.
#[must_use = "a flow is named as long as its guard lives"]
pub struct Flow {
    #[cfg(debug_assertions)]
    was: Option<&'static str>,
}

/// Names the flow the calling thread runs, `open` or `quit`, until the guard drops: a flow inside another names its
/// own waits.
pub fn flow(name: &'static str) -> Flow {
    #[cfg(debug_assertions)]
    {
        Flow { was: FLOW.try_with(|f| f.replace(name)).ok() }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = name;
        Flow {}
    }
}

#[cfg(debug_assertions)]
impl Drop for Flow {
    fn drop(&mut self) {
        if let Some(was) = self.was {
            let _ = FLOW.try_with(|f| f.set(was));
        }
    }
}

/// The waits the calling thread counted, in the order first made; none in a release build.
pub fn hits() -> Vec<Hit> {
    #[cfg(debug_assertions)]
    {
        HITS.try_with(|h| h.borrow().clone()).unwrap_or_default()
    }
    #[cfg(not(debug_assertions))]
    Vec::new()
}

/// The waits counted, a line a flow, the most made first, as the log takes them: names of code alone.
pub fn said() -> Vec<String> {
    let hits = hits();
    let mut flows: Vec<&'static str> = Vec::new();
    for hit in &hits {
        if !flows.contains(&hit.flow) {
            flows.push(hit.flow);
        }
    }
    flows
        .into_iter()
        .map(|flow| {
            let mut waits: Vec<&Hit> = hits.iter().filter(|h| h.flow == flow).collect();
            waits.sort_by_key(|h| std::cmp::Reverse(h.count));
            let listed: Vec<String> = waits.iter().map(|h| format!("{} {}", h.wait, h.count)).collect();
            format!("interface thread waits · {flow}: {}", listed.join(", "))
        })
        .collect()
}

#[cfg(test)]
mod tests;
