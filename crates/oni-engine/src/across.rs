//! A roll's files read across the cores: each waits on the disk, and on a phone on the system's own file service.

/// `read` on every item, in order, a share of them on each core; one alone on the caller's thread, under what it runs under.
pub fn each<P: Sync, T: Send>(items: &[P], read: impl Fn(&P) -> T + Sync) -> Vec<T> {
    let share = items.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    if share >= items.len() {
        return items.iter().map(read).collect();
    }
    let read = &read;
    std::thread::scope(|scope| {
        let parts: Vec<_> = items.chunks(share).map(|of| scope.spawn(move || of.iter().map(read).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_is_read_once_in_its_place() {
        for count in [0, 1, 3, 37] {
            let items: Vec<usize> = (0..count).collect();
            assert_eq!(each(&items, |i| i * i), items.iter().map(|i| i * i).collect::<Vec<_>>());
        }
        let items: Vec<usize> = (0..37).collect();
        // Twin: what an item reads stays its own.
        assert_ne!(each(&items, |i| i * i), each(&items, |i| (36 - i) * (36 - i)));
    }

    #[test]
    fn a_read_that_panics_is_told_as_its_own() {
        let told = std::panic::catch_unwind(|| each(&[1, 2], |i| assert!(*i < 2, "the second"))).unwrap_err();
        assert_eq!(told.downcast_ref::<&str>(), Some(&"the second"));
    }
}
