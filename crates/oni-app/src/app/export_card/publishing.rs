//! What the export surface shows.

use super::*;
use oni_i18n::tr;

impl Ctl {
    pub(super) fn publish_lines(&self) {
        let Some(w) = self.window() else { return };
        let lines: Vec<ExportLine> = {
            let c = self.export.borrow();
            (0..c.targets.len()).map(|i| c.line(i)).collect()
        };
        let model = self.export.borrow().model.clone();
        // A row is set only when it changed, so an unchanged preview is never handed over again.
        if model.row_count() == lines.len() {
            for (i, l) in lines.into_iter().enumerate() {
                if model.row_data(i).as_ref() != Some(&l) {
                    model.set_row_data(i, l);
                }
            }
        } else {
            model.set_vec(lines);
        }
        w.global::<Exporting>().set_lines(ModelRc::from(model));
        self.publish_sheet_view();
    }

    pub(super) fn publish_line(&self, i: usize) {
        let line = {
            let c = self.export.borrow();
            (i < c.targets.len()).then(|| c.line(i))
        };
        let model = self.export.borrow().model.clone();
        if let Some(line) = line
            && i < model.row_count()
        {
            model.set_row_data(i, line);
        }
        self.publish_sheet_view();
    }

    /// Every property the surface, the chip and the menus read, read before any is set.
    pub(in crate::app) fn publish_export(&self) {
        let Some(w) = self.window() else { return };
        let c = self.export.borrow();
        let e = w.global::<Exporting>();
        let space = c.settings.space().clone();
        let count = c.targets.len();
        let sheet = c.on_sheet();
        let batch = count > 1 && !sheet;
        e.set_shown(c.shown);
        e.set_on_paper(space.paper().is_some());
        e.set_count(count as i32);
        // One export at a time: the surface reopened meanwhile waits for the one under way.
        let subtitle = if c.exporting {
            let total = c.job.as_ref().map_or(0, |j| j.names.len());
            tr!("An export is under way, {done} of {total}: this one can start once it ends.", done = c.progress, total = total)
        } else if sheet && c.stopped.is_none() {
            tr!("{count} photos on one contact sheet. You will be asked for its name.", count = count)
        } else {
            export::subtitle(&c.targets, false, 0, c.stopped)
        };
        e.set_subtitle(subtitle.into());
        e.set_extension(format!(".{}", c.settings.format().file_extension()).into());
        e.set_format(Format::ALL.iter().position(|f| *f == c.settings.format()).unwrap_or(0) as i32);
        self.publish_plate(&c, &e);
        let on_profile = matches!(space, Space::Profile(_));
        e.set_space_tab(if on_profile || c.pending { 4 } else { Space::BUILT_IN.iter().position(|s| *s == space).unwrap_or(1) as i32 });
        let pending = c.pending && !on_profile;
        e.set_on_profile(on_profile);
        e.set_pending(pending);
        e.set_space_note(notes::space_note(&space, pending, &c.installed).into());
        if let Some(texts) = notes::changed(e.get_space_notes(), notes::space_notes()) {
            e.set_space_notes(texts);
        }
        if let Space::Profile(chosen) = &space {
            let (listed, titles) = c.profile_titles(chosen);
            let at = listed.iter().position(|p| p == chosen).unwrap_or(0);
            e.set_profiles(ModelRc::new(VecModel::from(titles.into_iter().map(SharedString::from).collect::<Vec<_>>())));
            e.set_profile(at as i32);
        }
        e.set_colour_only(c.colour_only);
        e.set_edited_in(notes::edited_in_note(c.edited_in.as_ref(), &space, batch).into());
        if let Some(texts) = notes::changed(e.get_edited_notes(), notes::edited_in_notes(c.edited_in.as_ref(), count > 1)) {
            e.set_edited_notes(texts);
        }
        e.set_compress(c.settings.compress_tiff);
        e.set_quality_fraction(Ctl::quality_fraction(c.settings.jpeg_quality));
        e.set_quality_readout(crate::fields::number(c.settings.jpeg_quality * 100.0, 0, false, crate::fields::Unit::Percent).into());
        let (wt, ht) = export::size_texts(c.full(), c.settings.resize);
        e.set_width_text(wt.into());
        e.set_height_text(ht.into());
        e.set_size_enabled(c.full().is_some());
        e.set_resized(c.settings.resize != Resize::Full);
        e.set_hdr(c.settings.hdr);
        let in_colour = export::in_colour(c.targets.iter().map(|t| &t.settings), sheet, &space);
        e.set_greyscale(c.settings.greyscale);
        e.set_grey_shown(in_colour != Some(export::InColour::Colour));
        e.set_grey_offered(in_colour.is_none());
        e.set_grey_note(notes::grey_note(in_colour).into());
        if let Some(texts) = notes::changed(e.get_grey_notes(), notes::grey_notes()) {
            e.set_grey_notes(texts);
        }
        e.set_sheet(c.sheet);
        e.set_bits(export::bits(c.settings.format()).into());
        let dims = c.full().map(|(fw, fh)| oni_settings::geometry::pixel_label(c.settings.resize.output_size(fw, fh)));
        e.set_dims(dims.unwrap_or_else(|| "—".into()).into());
        e.set_weight_label(if batch { tr("Estimated total size") } else { tr("Estimated size") }.into());
        e.set_weight(export::weight(c.estimate, if sheet { 1 } else { count }).into());
        e.set_low_precision(export::low_precision(c.low_precision, count).into());
        e.set_exporting(c.exporting);
        e.set_can_export(count > 0);
        e.set_key_title(if sheet { tr("EXPORT CONTACT SHEET").into() } else { label::key(count) }.into());
        e.set_gamut_title(if c.gamut { tr("Hide What This Screen Cannot Show") } else { tr("Show What This Screen Cannot Show") }.into());
        e.set_chip_title(space.title().into());
        e.set_chip_hint(notes::hint(&space).into());
        e.set_confirm_shown(c.confirm.is_some());
        e.set_notice_shown(c.notice.is_some());
        if let Some((title, message)) = &c.notice {
            e.set_notice_title(title.as_str().into());
            e.set_notice_message(message.as_str().into());
        }
        drop(c);
        self.publish_sheet_view();
        self.publish_job();
        self.publish_menus();
    }
}
