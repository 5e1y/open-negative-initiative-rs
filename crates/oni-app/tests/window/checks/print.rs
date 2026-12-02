//! The checks of the print, its black and white papers and its zones, by the name the runner prints and filters on.

use super::*;

/// Each check of a paper offered or of the print's zones by the name the runner prints and filters on.
pub(crate) const PRINT: &[(&str, fn())] = &[
    check!(zones::the_zones_switch_follow_the_photo_and_hide_under_its_tools),
    check!(zones::a_slider_s_picture_comes_at_most_a_frame_later_with_the_zones_and_the_histogram_keeps_its_pace),
    check!(silver_menu::the_grades_are_offered_on_a_black_and_white_photo_alone),
];
