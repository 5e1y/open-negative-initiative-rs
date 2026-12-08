//! The window's input, told to the interface before any item reads it: each press counted, which the
//! item holding the keyboard and the pickers read, and each key, which finds a holder first.

use crate::Outside;
use i_slint_core::item_tree::{ItemRc, ParentItemTraversalMode};
use i_slint_core::items::Flickable;
use i_slint_core::lengths::LogicalRect;
use slint::private_unstable_api::re_exports::WindowInner;
use slint::{ComponentHandle, Global};

/// Counts a press of any button; the window's pointer hook calls it before Slint dispatches it.
pub fn pressed<C>(window: &C)
where
    C: ComponentHandle,
    for<'a> Outside<'a>: Global<'a, C>,
{
    let outside = window.global::<Outside>();
    outside.set_presses(outside.get_presses().wrapping_add(1));
}

/// Before a key: Slint hands it to the item holding the keyboard and drops it once that item was
/// destroyed or hidden, as a key a press removed; `refocus` gives the keyboard to the monitor first.
pub fn keyed(window: &slint::Window, refocus: impl FnOnce()) {
    let inner = WindowInner::from_pub(window);
    let held = inner.focus_item.borrow().upgrade().is_some_and(|item| holds(&item));
    if !held {
        refocus();
    }
}

/// Slint's own rule for an item that keeps the keyboard, private to its crate: shown, or only scrolled
/// out of a Flickable's view, as a Tab leaves the item its smooth scroll glides to.
fn holds(item: &ItemRc) -> bool {
    if item.is_visible() {
        return true;
    }
    // An ancestor hides the item by its own rectangle, or by that rectangle within the clips above it.
    let geometry = absolute(item);
    let mut by_intersection = false;
    let mut parent = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(ancestor) = parent {
        if ancestor.borrow().as_ref().clips_children() {
            let own = absolute(&ancestor);
            let by_own = !overlaps(own, geometry);
            if by_own || (!by_intersection && !overlaps(own.intersection(&clip_above(&ancestor)).unwrap_or_default(), geometry)) {
                if ancestor.downcast::<Flickable>().is_some() && holds(&ancestor) {
                    return true;
                }
                if by_own {
                    return false;
                }
                by_intersection = true;
            }
        }
        parent = ancestor.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    false
}

/// An item's rectangle in the window's points.
fn absolute(item: &ItemRc) -> LogicalRect {
    let geometry = item.geometry();
    LogicalRect::new(item.map_to_window(geometry.origin), geometry.size)
}

/// What the clipping ancestors of `item` leave of the window.
fn clip_above(item: &ItemRc) -> LogicalRect {
    let mut clip = LogicalRect::from_size((f32::MAX, f32::MAX).into());
    let mut parent = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(ancestor) = parent {
        if ancestor.borrow().as_ref().clips_children() {
            clip = absolute(&ancestor).intersection(&clip).unwrap_or_default();
        }
        parent = ancestor.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    clip
}

/// Whether `clip` leaves any of `geometry`, an edge touched counting.
fn overlaps(clip: LogicalRect, geometry: LogicalRect) -> bool {
    let (clip, geometry) = (clip.to_box2d(), geometry.to_box2d());
    !clip.is_empty()
        && clip.max.x >= geometry.min.x
        && clip.max.y >= geometry.min.y
        && clip.min.x <= geometry.max.x
        && clip.min.y <= geometry.max.y
}
