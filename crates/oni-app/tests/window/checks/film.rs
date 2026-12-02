//! The checks of scanning film, picking its bare film and repairing its scratches, by the name the runner prints and filters on.

use super::*;

/// Each check of a scan or a scratch by the name the runner prints and filters on.
pub(crate) const FILM: &[(&str, fn())] = &[
    check!(scratches::a_click_finds_a_scratch_repair_keeps_it_and_every_way_back_takes_it_away),
    check!(scratches::a_hand_clicks_to_seek_and_drags_to_pan_and_every_failure_is_told),
    check!(scratch_film::a_black_and_white_roll_with_no_base_picks_its_clear_film_in_the_tool_alone),
    check!(scratch_part::a_faint_part_of_a_scratch_answers_the_slider_and_its_repair_stops_with_it),
    check!(scratch_view::scratches_shows_the_whole_scan_and_every_way_out_its_crop_again),
    check!(scan_behind::a_first_frame_is_edited_while_the_others_are_scanned_behind_it),
    check!(scanning::a_strip_is_looked_over_then_scanned_into_a_roll_its_next_strips_join),
    check!(scan_states::every_state_of_the_scan_sheet_shows_whole_and_a_long_roll_keeps_its_frame_in_view),
    check!(scan_states::scanners_are_looked_for_once_at_a_time_and_a_look_that_panics_still_answers),
    check!(scan_undone::a_scan_that_saves_nothing_takes_its_own_roll_back_even_as_the_app_quits),
    check!(scan_undone::a_launch_on_a_roll_taken_back_opens_and_scans_where_it_lay),
    check!(base_view::pick_film_base_shows_the_whole_scan_and_every_way_out_its_crop_again),
    check!(base_view::skip_while_the_pick_is_armed_shows_the_crop_again),
];
