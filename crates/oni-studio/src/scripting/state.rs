//! The studio's state as a check reads it: what shows, the photo open and its values, the sheets, the Kit, written as
//! JSON by a script's `state <file>` so a flow check asserts on the studio as the hand left it.

use crate::studio::Studio;
use gpui::Context;
use serde_json::{Map, Value, json};
use std::path::Path;

impl Studio {
    /// Whether what a script's `until` waits on is reached: `prepared` (no Prepare under way or awaited), `landing` (a
    /// roll measured being written), `shown` (a picture on the canvas), `standing` (a preview standing for it), `dust` (no De-dust reading), `kit` (no call to
    /// The Lens DB), `exported`, `editing`, `written` (no gesture's photos nor sidecar write waiting), `saved` (the open photos'
    /// sidecars hold what they show), `tiles` (every correction's dust drawn), `balanced` (no balance over the selection under way).
    pub fn reached(&self, what: &str, cx: &Context<Self>) -> bool {
        match what {
            "written" => !self.store.deferring() && !self.store.writer().is_some_and(|w| w.busy(std::time::Duration::MAX)),
            "saved" => self.store.kept(),
            "prepared" => self.prepare.unprepared.is_empty() && self.prepare.progress.is_none() && self.prepare.placing.is_none(),
            "landing" => self.prepare.writing.is_some(),
            "shown" => self.canvas.read(cx).shown.is_some(),
            "standing" => self.canvas.read(cx).standing.stand.is_some(),
            "dust" => !self.editor.finder.busy(),
            "tiles" => self.dust_drawn(),
            "healed" => self.dust_pending().is_empty(),
            "kit" => !self.kit.sending && !self.kit.searching,
            "exported" => self.export.running.is_none() && !self.export.asking,
            "editing" => self.editing,
            "renaming" => self.gallery.sides.nav.as_ref().is_some_and(|n| n.renaming.is_some()),
            "lead" => self.lead().is_some(),
            "read" => self.loading.reading.is_none(),
            "balanced" => self.loading.balance.is_none(),
            _ => true,
        }
    }

    /// The state written to `to`; a file a check reads, never the log.
    /// Each slider's value over the photos shown, `mixed` where they hold their own.
    fn values_shown(&self) -> Map<String, Value> {
        let photos = self.store.lives();
        let shown = |p: &oni_params::Param| p.value_over(&photos).map(|v| (p.id.to_string(), v.same().map_or(json!("mixed"), |v| json!(v))));
        oni_params::all().iter().filter_map(shown).collect()
    }

    /// The open photos' writes: whether their sidecars hold what they show, whether a write waits or runs, and each slider's
    /// value as the open photo's sidecar file holds it, read past any write not yet on disk.
    fn writes_state(&self) -> Value {
        let waiting = self.store.writer().is_some_and(|w| w.busy(std::time::Duration::MAX));
        let file = self.store.path().and_then(|p| std::fs::read(oni_settings::sidecar::url_for(Path::new(p))).ok());
        let filed = file.and_then(|bytes| oni_settings::document::decode(&bytes).ok()).map(|d| d.settings);
        let value = |s: &oni_settings::PipelineSettings, p: &oni_params::Param| Some((p.id.to_string(), json!(p.value_over(&[s])?.same()?)));
        let values = filed.map(|s| oni_params::all().iter().filter_map(|p| value(&s, p)).collect::<Map<String, Value>>());
        json!({ "saved": self.store.kept(), "waiting": waiting, "filed": values })
    }

    /// The sliders, choices and switches the photos shown hold apart.
    fn mixed(&self) -> Vec<&'static str> {
        let photos = self.store.lives();
        let apart = |p: &oni_params::Param| {
            let value = p.value_over(&photos).map(|v| v.same().is_none());
            let chosen = p.chosen_over(&photos).map(|v| v.same().is_none());
            value.or(chosen).or(p.on_over(&photos).map(|v| v.same().is_none())).unwrap_or(false)
        };
        oni_params::all().iter().filter(|p| apart(p)).map(|p| p.id).collect()
    }

    pub fn write_state(&mut self, to: &Path, cx: &Context<Self>) {
        let roll = self.roll_shown().map(|(film, _)| json!({ "name": film.name, "body": film.camera_body, "lens": film.lens, "year": film.shot_date.map(|d| oni_library::info::ymd(d).0) }));
        let name = |p: &str| Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let values = self.values_shown();
        let medals: Map<String, Value> = self.gallery.medals.iter().map(|(p, m)| (name(p), json!(format!("{m:?}")))).collect();
        let canvas = self.canvas.read(cx);
        let pieces = |kind| self.kit.kept.of(kind).map(|p| p.name.clone()).collect::<Vec<_>>();
        let shown = self.loupe_shown().map(|(_, size, m)| json!({ "size": size, "ratio": m }));
        let loupe = json!({ "ratio": self.editor.panel.details.ratio, "shown": shown });
        let mut state = json!({
            "editing": self.editing,
            "photos": self.paths.iter().map(|p| name(p)).collect::<Vec<_>>(),
            "index": self.index,
            "photo": self.paths.get(self.index).map(|p| name(p)),
            "selected": self.selected,
            "tab": format!("{:?}", self.editor.tab),
            "notice": self.notice.words().map(|w| oni_i18n::spoken(&w)),
            "sheets": { "settings": self.settings_sheet.open, "export": self.export.sheet.open, "kit": self.kit.picking, "report": self.report_open() },
            "report_message": self.report_message(cx),
            "overlays": {
                "welcome": self.welcome.is_some(),
                "wrapped": self.wrapped.shown,
                "presets_editor": self.shelf.editor.is_some(),
                "log": crate::help::diagnostic::shown(),
            },
            "renders": canvas.landings.len(),
            "shown": canvas.shown.is_some(),
            "can_undo": self.store.can_undo(),
            "values": values,
            "armed": self.armed().map(|a| a.id()),
            "unprepared": self.prepare.unprepared,
            "medals": medals,
            "filter": self.gallery.filter.medal.map(|m| format!("{m:?}")),
            "failure": self.converting.failure.as_ref().map(|f| f.path.clone()),
            "project": self.projects.showing.is_some(),
            "popup": self.popup.as_ref().map(crate::app::popup::Popup::labels),
            "projects": self.projects.file.projects.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
            "window_step": self.prepare.placing.is_some(),
            "preparing": self.prepare.progress,
            "split": self.editor.split,
            "history_shown": self.editor.history.shown,
            "presets": self.shelf.held.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
            "together": self.together(),
            "trash_open": self.gallery.trash_open,
            "trashed": self.gallery.trashed.iter().map(|p| name(p)).collect::<Vec<_>>(),
            "shown_photos": self.shown().iter().map(|&i| name(&self.paths[i])).collect::<Vec<_>>(),
            "roll": roll,
            "columns": self.gallery.columns,
            "dust_found": self.dust_found(),
            "kit": {
                "linked": self.kit.linked(),
                "waiting": self.kit.waiting(),
                "bodies": pieces(oni_tldb::Kind::Camera),
                "lenses": pieces(oni_tldb::Kind::Lens),
                "found": self.kit.found.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                "picks": self.kit.picks.len(),
            },
        });
        (state["kit"]["typed"], state["kit"]["known"]) = (json!([self.kit.collection.bodies, self.kit.collection.lenses]), self.known_state());
        (state["settings_page"], state["dust_veil"]) = (self.settings_sheet.page.into(), self.found_veil(cx).is_some().into());
        state["split_names"] = json!(self.editor.split.map(|_| self.split_names()));
        let (title, key) = self.notice.heading().unzip();
        (state["notice_title"], state["notice_key"]) = (json!(title.map(|t| oni_i18n::spoken(&t))), json!(key.flatten()));
        state["folded"] = json!(self.editor.panel.folded.iter().collect::<std::collections::BTreeSet<_>>());
        (state["cursor"], state["revealed"]) = (json!(self.cursor()), json!(self.selected_shown().map(|i| name(&self.paths[i]))));
        state["banner"] = self.banner_state();
        (state["preset_deck"], state["preset_saving"]) = (json!(self.shelf.deck), json!(self.shelf.saving.as_ref().map(|s| s.named(cx))));
        state["load_bar"] = json!(self.load_state().map(|(title, count, fraction)| json!({ "title": oni_i18n::spoken(&title), "count": count, "fraction": fraction })));
        let off = self.popup.as_ref().map(|p| p.entries.iter().filter(|e| e.line.off).map(|e| e.line.words.to_string()).collect::<Vec<_>>());
        state["popup_off"] = json!(off);
        state["popup_lines"] = self.popup.as_ref().map_or(Value::Null, crate::app::popup::Popup::lines_state);
        state["bar_key"] = crate::ds::geom::get("paste-all").map(|b| f32::from(b.size.width)).into();
        state["chrome"] = self.chrome_state();
        (state["loupe"], state["own"]) = (loupe, self.own_state());
        let presets: Vec<String> = self.kept_presets().into_iter().map(|k| k.name).collect();
        let quality = self.export_kept().jpeg_quality;
        state["export"] = json!({ "presets": presets, "quality": quality, "weight": self.export.sheet.weight.weighed, "naming": self.export.sheet.naming.is_some() });
        state["export"]["asking"] = json!(self.export.asking);
        state["export"]["lines"] = self.lines_state();
        let line = self.export.sheet.line.rows.first().and_then(Option::as_ref).map(|l| (&l.row.name, &l.row.metadata));
        state["export"]["line"] = line.map_or(Value::Null, |(n, m)| json!({ "name": n, "camera": m.camera, "film": m.film, "iso": m.iso, "date": m.date }));
        state["export"]["menu"] = json!(self.popup.as_ref().map(|p| p.labels()).unwrap_or_default());
        state["library"] = json!(self.library_rows());
        state["library_hidden"] = json!(self.editor.library_hidden);
        state["project_tree"] = json!(self.tree_rows());
        state["column"] = self.column_state();
        (state["geometry"], state["kept"]) = (json!(self.settings().geometry), json!(self.kept_size(cx)));
        state["corrections"] = json!(self.settings().corrections.len());
        let s = self.settings();
        state["editors"] = json!({ "curves": s.manual_curves, "saturation": s.saturation.points, "mixer": s.spectrogram, "band": self.editor.panel.plots.band });
        (state["levels"], state["low_precision"]) = (json!(s.levels), json!(self.low_precision()));
        state["levels_count"] = json!(self.editor.panel.levels.plot.read(cx).total());
        state["masks"] = json!(oni_engine::flat_fields::entries(&self.support).iter().map(|e| (e.id.clone(), json!(e.name))).collect::<Map<String, Value>>());
        state["project_info"] = json!(self.gallery.sides.project.as_ref().map(|p| p.state(cx)));
        (state["bands"], state["roll_waits"], state["tree"]) = (self.bands_state(), json!(self.roll_waits()), self.tree_state());
        (state["strip"], state["place"]) = (self.strip_state(), json!(self.place(self.index)));
        state["hint"] = json!(self.status_hint());
        state["read_only"] = json!(self.editing && self.store.path().is_some() && !self.store.writable());
        state["migration"] = self.migration_state();
        (state["unsaved"], state["writes"]) = (self.unsaved_state(), self.writes_state());
        state["filter_face"] = json!(crate::gallery::filter::face(&self.gallery.filter));
        state["copying"] = json!({ "asked": self.editor.copying.rows, "at_once": self.editor.copying.at_once, "board": self.store.board.settings.is_some() });
        state["fitted"] = json!(self.editor.viewport.scale.is_none());
        state["floating"] = self.floating_state();
        state["scrollers"] = crate::ds::scroller::state();
        state["close_asked"] = json!(self.close_asked);
        state["ask"] = self.ask_state();
        state["mask_frame"] = json!(self.prepare.digitised.mask_frame.as_deref().map(name));
        let renames = |b: &(String, String, Vec<usize>)| b.2.first().and_then(|&i| self.heading_renames(i)).map(|f| oni_library::paths::name(&f));
        state["heading_renames"] = json!(self.gallery_bands(&self.shown()).iter().map(renames).collect::<Vec<_>>());
        state["close_message"] = json!(self.close_question(None).map(|q| q.message));
        state["invite"] = json!(self.invite_shown());
        let standing = &self.canvas.read(cx).standing;
        state["stand_in"] = json!(standing.standing().map(|(s, _)| s.kind));
        state["canvas_photo"] = json!(self.canvas.read(cx).shown.as_ref().map(|l| name(&l.path)));
        let scans = self.renderer.engine.get().and_then(|e| e.lock().ok()).map(|e| (e.scans_made(), e.provisional()));
        state["scans"] = json!(scans.map(|(made, provisional)| json!({ "made": made, "provisional": provisional })));
        state["stood"] = json!(standing.stood);
        let flying = standing.flying().and(standing.standing());
        state["flight"] = json!({ "picture": flying.map(|(s, _)| s.kind), "armed": standing.armed.is_some(), "stand_size": standing.standing().map(|(s, _)| s.size) });
        (state["side"], state["grid_scroll"]) = (json!(self.side().map(|s| format!("{s:?}"))), json!(self.gallery.scroll));
        state["homing"] = json!(self.gallery.homing.as_ref().filter(|h| h.travel.gone().is_some()).map(|h| h.index));
        state["homing_picture"] = json!(self.gallery.homing.as_ref().filter(|h| h.travel.gone().is_some()).map(|h| h.picture.name()));
        state["dragging"] = json!(cx.has_active_drag());
        state["roll_scope"] = json!(self.roll.as_ref().map(|r| json!({ "measured": r.measured, "unmeasured": r.unmeasured.len() })));
        state["tiles"] = json!(self.gallery.tiles.len());
        state["drawn"] = json!(crate::gallery::DRAWN.load(std::sync::atomic::Ordering::Relaxed));
        state["decoded"] = json!(crate::editor::canvas::DECODED.load(std::sync::atomic::Ordering::Relaxed));
        let film = oni_params::all().iter().find(|p| p.id == "film.stock").and_then(|p| p.choice());
        state["film"] = json!(film.map(|c| crate::editor::panel::chosen_name(c, self.settings(), self.prefs)));
        state["films"] = json!(oni_settings::VirtualStock::all().iter().map(|v| v.name()).collect::<Vec<_>>());
        state["prepare_window"] = json!(self.prepare.placing.map(|p| p.window));
        let floor = &self.prepare.floor;
        let screens = json!({ "name": floor.name, "voted": floor.voted, "negatives": floor.negatives.iter().flatten().count() });
        state["prepare"] = json!({ "left_out": self.others().len(), "writing": self.prepare.writing.is_some(), "floor": screens, "order": self.prepare.digitised.order.map(|o| o.label()) });
        let shown = self.prepare.placing.map(|p| self.measured_frames().get(p.shown).map(|f| oni_library::paths::name(f)));
        let (p, name) = (&self.prepare, |f: &String| oni_library::paths::name(f));
        let frames: Vec<String> = self.measured_frames().iter().map(name).collect();
        let (roll, flat) = (p.on.as_ref().map(name), json!({ "mask": self.flat().mask, "amount": self.flat().amount, "custom": self.flat().custom }));
        state["flat_field"] = json!(self.settings().flat_field);
        state["prepare_step"] = json!({ "asked": p.asked, "shown": shown, "status": self.prepare_status(), "demo": p.tutorial.shown.is_some(), "roll": roll,
            "frames": frames, "flat": flat, "from_editor": p.from_editor });
        state["readings"] = json!(oni_engine::measuring::READINGS.load(std::sync::atomic::Ordering::SeqCst));
        state["reading"] = json!(self.editor.reading);
        state["failure_says"] = json!(self.converting.failure.as_ref().map(|f| (f.title.clone(), f.detail.clone())));
        state["mixed"] = json!(self.mixed());
        state["open"] = json!(self.open_photos().into_iter().map(|i| name(&self.paths[i])).collect::<Vec<_>>());
        state["resets"] = json!(self.resets_shown());
        state["stirred"] = json!(oni_params::all().iter().filter(|p| crate::ds::rail::stirred(p.id).is_some()).map(|p| p.id).collect::<Vec<_>>());
        state["stocks"] = json!({"chosen": self.prepare.stock, "open": self.listing, "first": self.editor.panel.stock_search.as_ref().and_then(|s| s.first.get())});
        (state["stock_menu"], state["dust"]) = (self.stock_menu_state(), self.dust_state(cx));
        state["panel"] = json!(oni_params::all().iter().filter(|p| p.shown_over(&self.store.lives(), self.prefs)).map(|p| p.id).collect::<Vec<_>>());
        state["folder"] = json!(self.paths.get(self.index).map(|p| oni_library::paths::parent(p)));
        (state["manual"], state["wrapped"]) = (json!(crate::help::manual::asked()), self.wrapped_state());
        (state["empty"], state["shown_folder"]) = (json!(self.emptiness().map(|(title, ..)| title)), json!(self.shown_folder()));
        (state["starter"], state["tip"]) = (json!(crate::app::starter::standing()), json!(crate::ds::told_last().map(|t| t.to_string())));
        let bounds = |b: gpui::Bounds<gpui::Pixels>| json!([b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from));
        state["probes"] = Value::Object(crate::ds::geom::all().into_iter().map(|(n, b)| (n, bounds(b))).collect());
        (state["help"], state["keyboard"]) = (json!(crate::help::card::open_subject()), crate::ds::keycap::focus::state());
        state["prepare_film"] = json!(format!("{:?}", self.prepare.film));
        (state["menus"], state["claimed"], state["live"]) = (self.menus_state(cx), json!(crate::app::menus::claimed()), json!(crate::app::menus::lived()));
        state["sharing"] = json!(self.sharing_shown());
        (state["status"], state["pictures"]) = (json!(self.status_words(cx)), json!(self.renderer.pictures.sizes()));
        (state["said"], state["gallery_scroll"]) = (json!(self.said_words(cx).map(|w| oni_i18n::spoken(&w))), json!(self.gallery.scroll));
        if let Ok(text) = serde_json::to_string_pretty(&state) {
            let _ = std::fs::write(to, text);
        }
    }
}
