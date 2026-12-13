//! The listing as one frame lays it, worked out once at the frame's top: the photos the gallery shows, their bands, each
//! photo's place on its roll and the ONI Trash's folders. A frame reads it; a gesture or a script works it out afresh.

use crate::studio::Studio;
use oni_library::film_group::FilmGroup;

/// A frame's listing: the photos shown by index, their bands' titles, trails and photos, each photo's place and count on
/// its roll, and the ONI Trash's folders while the gallery or the column shows them.
#[derive(Default)]
pub struct Listing {
    pub shown: Vec<usize>,
    pub bands: Vec<(String, String, Vec<usize>)>,
    pub places: Vec<(usize, usize)>,
    pub trash: Vec<FilmGroup>,
}

impl Listing {
    /// Photo `i`'s place on its roll from 1 and the roll's count, of `n` photos listed.
    pub fn place(&self, i: usize, n: usize) -> (usize, usize) {
        self.places.get(i).copied().unwrap_or((i + 1, n))
    }
}

impl Studio {
    /// The listing as the photos, the filter, the marks and the bands stand now.
    pub fn listing(&self) -> Listing {
        let heads = self.gallery.trash_open && self.projects.showing.is_none();
        let trash = if heads || self.trash_unfolded() { self.trash_groups() } else { Vec::new() };
        let (shown, every) = (self.shown(), (0..self.paths.len()).collect::<Vec<_>>());
        let all = self.bands_among(&every, &trash);
        let bands = if shown == every { all.clone() } else { self.bands_among(&shown, &trash) };
        Listing { places: crate::gallery::bands::places_of(every.len(), &all), shown, bands, trash }
    }

    /// The frame's listing worked out before anything lays it.
    pub fn lay_listing(&mut self) {
        self.gallery.frame = self.listing();
    }
}
