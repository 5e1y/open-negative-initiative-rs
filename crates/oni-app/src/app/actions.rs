//! The one place bar keys, menu items and shortcuts meet: `act`, and what the app keeps for the next launch.

use super::*;

impl Ctl {
    // MARK: - Gestures

    /// Bar keys, menu items and shortcuts meet here.
    pub fn act(self: &Rc<Self>, action: Act) {
        let Some(w) = self.window() else { return };
        let app = w.global::<App>();
        // Export and Prepare the Roll hide the info sidebar as the editor does, its typing kept.
        if matches!(action, Act::Export | Act::PrepareRoll) && app.get_gallery() {
            self.commit_info_drafts();
        }
        match action {
            Act::Undo | Act::Redo => self.history_step(action == Act::Undo),
            Act::PrepareRoll => self.prepare_roll(),
            Act::LeaveRoll => self.leave_roll(),
            Act::ToggleMode if self.state.borrow().prepare.shown => {}
            Act::Reset => self.reset_all(),
            Act::Export => self.export_act(),
            Act::ToggleMode => self.toggle_mode(),
            Act::HidePanel => app.set_panel_hidden(!app.get_panel_hidden()),
            Act::HideLibrary => app.set_library_hidden(!app.get_library_hidden()),
            Act::Smaller | Act::Larger if app.get_gallery() => {
                let by = if action == Act::Larger { 1 } else { -1 };
                let columns = gallery::column_step(self.state.borrow().columns, by);
                self.state.borrow_mut().columns = columns;
                self.remember(preferences::GALLERY_COLUMNS, columns.into());
                self.relayout();
            }
            Act::Smaller | Act::Larger => self.step_zoom(if action == Act::Larger { 1 } else { -1 }),
            Act::Fit => self.navigate(|v, _, _| v.fit()),
            Act::Compare if !app.get_gallery() && self.state.borrow().frame.is_some() => self.toggle_compare(),
            Act::Zones => self.toggle_zones(),
            Act::ScreenGamut => {
                self.toggle_screen_gamut();
                self.gamut_kept();
                self.publish_settings();
            }
            Act::BiggerBrush | Act::SmallerBrush if self.painting() => {
                // Four pixels a key, inside the brush's range.
                let by = if action == Act::BiggerBrush { 4.0 } else { -4.0 };
                let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
                {
                    let mut s = self.state.borrow_mut();
                    s.brush = (f64::from(s.brush) + by).clamp(low, high) as f32;
                }
                self.keep_brush();
                self.publish_dedust();
            }
            Act::BiggerBrush | Act::SmallerBrush => {}
            Act::Correction if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Dedust),
            Act::Scratches if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Scratches),
            Act::Framing if self.state.borrow().frame.is_some() && !self.together_shown() => self.toggle_tool(crate::PanelTab::Crop),
            Act::CancelTool => {
                self.cancel_frame_tools();
            }
            Act::Mirror => self.framing_act(action),
            Act::ToggleSound => {
                let muted = !self.state.borrow().muted;
                self.state.borrow_mut().muted = muted;
                self.remember(preferences::SOUND_MUTED, muted.into());
                self.publish_settings();
            }
            Act::FullDecode => {
                let whole = !crate::render::FULL_DECODE.load(std::sync::atomic::Ordering::Relaxed);
                crate::render::FULL_DECODE.store(whole, std::sync::atomic::Ordering::Relaxed);
                self.remember(preferences::FULL_DECODE, whole.into());
                self.publish_settings();
            }
            Act::KeepZoom => {
                let keep = !crate::viewport::KEEP_ZOOM.load(std::sync::atomic::Ordering::Relaxed);
                crate::viewport::KEEP_ZOOM.store(keep, std::sync::atomic::Ordering::Relaxed);
                self.remember(preferences::KEEP_ZOOM, keep.into());
                self.publish_settings();
            }
            Act::FiltrationCmy => {
                let cmy = !self.state.borrow().preferences.filtration_cmy();
                self.remember(preferences::FILTRATION_CMY, cmy.into());
                self.publish_settings();
                self.publish_mode();
            }
            Act::ShareInvite => {
                let hidden = self.state.borrow().preferences.export_invite();
                self.remember(preferences::EXPORT_INVITE_HIDDEN, hidden.into());
                self.publish_settings();
            }
            Act::AutoWhitePointAfterPrepare => {
                let on = !self.state.borrow().preferences.auto_modes().white;
                self.remember(preferences::AUTO_WHITE_POINT, on.into());
                self.rest_on_auto_modes();
            }
            Act::WholeRollAfterPrepare => {
                let whole = !self.state.borrow().preferences.whole_roll_after_prepare();
                self.remember(preferences::WHOLE_ROLL_AFTER_PREPARE, whole.into());
                self.publish_settings();
            }
            Act::CycleFilter => self.cycle_filter(),
            Act::ShowSelected => self.show_selected(),
            Act::Copy => self.copy_settings(),
            Act::Paste => self.paste(),
            Act::PasteToRoll => self.paste_to_roll(),
            Act::CopyFraming => {
                self.state.borrow_mut().store.copy_framing();
                self.board_out(crate::pasteboard::FRAMING);
                self.publish_framing();
            }
            Act::PasteFraming | Act::PasteFramingToRoll => self.paste_framing(action == Act::PasteFramingToRoll),
            Act::Remove => self.move_to_trash(),
            Act::Restore => {
                let picked: Vec<String> = {
                    let s = self.state.borrow();
                    s.order.iter().filter(|p| s.trash_picks.selection.contains(*p)).cloned().collect()
                };
                self.restore(&picked);
            }
            Act::NewRoll if app.get_gallery() => self.new_roll(),
            Act::NewProject => self.new_project_from_targets(),
            Act::SelectAll => self.select_roll(),
            Act::ResetToDefault if app.get_gallery() => self.ask_reset_to_default(),
            Act::Ungroup => self.ungroup(),
            Act::Open => self.pick(false),
            Act::AddFolder => self.pick(true),
            Act::Refresh => self.refresh(),
            Act::AutoBalance => self.auto_balance(oni_core::balance::Auto::Neutral),
            // The gallery's roll: the editor's film drops its menu under its key.
            Act::SelectRollType => {
                if app.get_gallery() {
                    self.select_roll_type();
                }
            }
            Act::SavePreset => self.save_preset(),
            Act::EditPresets => self.edit_presets(None),
            Act::ImportPresets => self.import_presets(),
            Act::PastePresetCode => self.paste_preset_code(),
            Act::ShowPresets => self.show_presets_folder(),
            Act::Console => self.open_console(),
            Act::Welcome => {
                self.replay_welcome();
            }
            Act::WhatsNew => {
                self.show_whats_new_again();
                self.replay_welcome();
            }
            Act::Report => self.open_report(),
            Act::CheckUpdates | Act::Update => self.check_for_updates(true),
            Act::Wrapped => self.show_wrapped(super::year::told_year(oni_library::wrapped::today())),
            Act::PairPhone => self.pair_phone(),
            Act::ScanFilm => self.scan_film(),
            Act::Settings => self.open_settings(),
            Act::CloseSettings => self.close_settings(),
            Act::ClosePairing => self.close_pairing(),
            Act::ForgetPhones => self.forget_phones(),
            Act::MedalNone => self.label(Medal::None),
            Act::MedalGold => self.label(Medal::Gold),
            Act::MedalSilver => self.label(Medal::Silver),
            Act::MedalBronze => self.label(Medal::Bronze),
            Act::Rotate | Act::MirrorVertically | Act::ResetCrop | Act::WindowArm | Act::WindowCopy | Act::WindowPaste | Act::WindowReset => self.framing_act(action),
            // A gesture its moment does not allow.
            Act::Compare | Act::Correction | Act::Scratches | Act::Framing | Act::NewRoll | Act::ResetToDefault => {}
        }
        self.publish_bar();
    }

    /// A preference written for the next launch; a failed write is said, the session going on.
    pub(super) fn remember(&self, key: &str, value: serde_json::Value) {
        let written = self.state.borrow_mut().preferences.set(key, value);
        if let Err(e) = written {
            self.say(&tr!("The preference cannot be kept: {e}", e = e));
        }
    }

    /// Command-Q, the app menu or the Dock: what closing the window asks, the window brought forward and out of the Dock
    /// to ask it; whether to quit now.
    fn quit_answered(self: &Rc<Self>) -> bool {
        if self.close_requested() == slint::CloseRequestResponse::HideWindow {
            return true;
        }
        if let Some(w) = self.window() {
            use slint::winit_030::WinitWindowAccessor;
            w.window().with_winit_window(|window| {
                window.set_minimized(false);
                window.focus_window();
            });
        }
        false
    }

    /// The sidecar written before the window goes; a write
    /// that fails asks first, Cancel keeping the app open to free space or reconnect the volume.
    pub(super) fn close_requested(self: &Rc<Self>) -> slint::CloseRequestResponse {
        // A roll in preparation keeps its current step, which otherwise only a step change writes.
        self.flush_drafts();
        if self.state.borrow().quitting {
            return slint::CloseRequestResponse::HideWindow;
        }
        let failure = self.state.borrow_mut().store.flush();
        let failure = failure.map(|message| self.open_absence(message));
        // Edits kept from a refused write are lost on quitting too, so they ask the same.
        let kept = self.state.borrow().store.unsaved().first().map(|u| u.message.clone());
        let cut = cut_short(self.export_under_way(), self.scan_under_way());
        let Some(message) = failure.or(kept) else {
            let Some((title, message)) = cut else { return slint::CloseRequestResponse::HideWindow };
            self.ask(title, &message, tr("Quit Anyway"), false, Pending::QuitAnyway);
            return slint::CloseRequestResponse::KeepWindowShown;
        };
        let unsaved = tr!("{message}\n\nQuitting now discards the changes made since the last successful save. Cancel to keep the app open and fix the problem, for instance by freeing space or reconnecting the volume the originals live on.", message = message);
        // Quitting anyway cuts the work under way short too, and nothing asks again.
        let message = std::iter::once(unsaved).chain(cut.map(|(_, message)| message)).collect::<Vec<_>>().join("\n\n");
        self.ask(tr("Your latest settings could not be saved"), &message, tr("Quit Anyway"), false, Pending::QuitAnyway);
        slint::CloseRequestResponse::KeepWindowShown
    }

    /// The photos written and those asked of an export under way.
    pub(super) fn export_under_way(&self) -> Option<(usize, usize)> {
        let c = self.export.borrow();
        c.exporting.then(|| (c.progress, c.job.as_ref().map_or(0, |j| j.names.len())))
    }
}

/// Whether the app may quit when the system asks, as the window's close asks; with no app yet, or its state held by a
/// gesture under way, it waits for another ask rather than lose what it holds.
pub(super) fn quit_asked() -> bool {
    let Some(ctl) = SHELL.with(|s| s.borrow().upgrade()) else { return true };
    if ctl.state.try_borrow_mut().is_err() {
        return false;
    }
    ctl.quit_answered()
}

/// What quitting now would leave undone, its title and its words: the export and the scan under way, each with what
/// is done and what was asked.
fn cut_short(export: Option<(usize, usize)>, scan: Option<(usize, usize)>) -> Option<(&'static str, String)> {
    let title = match (export, scan) {
        (None, None) => return None,
        (Some(_), None) => tr("An export is under way"),
        (None, Some(_)) => tr("A scan is under way"),
        (Some(_), Some(_)) => tr("An export and a scan are under way"),
    };
    let export = export.map(|(done, total)| {
        tr!("{done} of {total} photos are written. Quitting now stops the export, and the photos left are not written.", done = done, total = total)
    });
    let scan = scan.map(|(done, total)| {
        tr!("{done} of {total} frames are saved. Quitting now stops the scan, and the frames left are not scanned.", done = done, total = total)
    });
    Some((title, export.into_iter().chain(scan).collect::<Vec<_>>().join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::cut_short;

    #[test]
    fn quitting_names_every_work_it_would_cut_short() {
        let (export, scan) = (Some((12, 34)), Some((5, 6)));
        let said = |export, scan| cut_short(export, scan).expect("something under way");
        let (alone, other, both) = (said(export, None), said(None, scan), said(export, scan));
        assert_eq!(both.1, format!("{}\n\n{}", alone.1, other.1));
        assert!(both.0 != alone.0 && both.0 != other.0);
        assert!(both.1.contains("12") && both.1.contains('5'));
        // Twins: one alone says nothing of the other, and neither asks nothing.
        assert!(!alone.1.contains('5') && !other.1.contains("12"));
        assert_eq!(cut_short(None, None), None);
    }
}
