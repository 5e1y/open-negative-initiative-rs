//! The info sidebar: the roll's or the project's name, stock, date, body and description; the ONI
//! Trash's count and its Restore key.

use super::*;
use oni_library::history::Marker;
use oni_settings::dyes::dye_set;
use oni_settings::ConversionMode;
use oni_settings::film::FilmStockKind;

impl Ctl {
    /// The sidebar of what the gallery stands on; a roll never prepared shows Prepare's film step there alone, loaded on
    /// the selection, so it is told what it was shot on and digitised with before PREPARE THE ROLL.
    pub(in crate::app) fn publish_info(&self) {
        let staged = self.info_shown();
        crate::app::with_shell(move |c| if staged { c.stage_roll() } else { c.unstage_roll() });
    }

    /// The sidebar laid; whether it shows a roll never prepared.
    fn info_shown(&self) -> bool {
        let Some(w) = self.window() else { return false };
        let lib = w.global::<Library>();
        let mut s = self.state.borrow_mut();
        if s.org.projects_surface {
            lib.set_roll_unmeasured(false);
            let Some(group) = s.project_group() else {
                lib.set_info_kind(crate::InfoKind::None);
                lib.set_info_empty(tr("Select a project").into());
                s.org.info_loaded = None;
                return false;
            };
            lib.set_info_kind(crate::InfoKind::Project);
            lib.set_info_title(group.project.name.clone().into());
            let stocks: Vec<StockCount> = oni_library::info::stocks(&group.entries, &s.roll_markers())
                .into_iter()
                .map(|(k, n)| {
                    let artwork = crate::stocks::icon(k.id);
                    StockCount {
                        name: crate::stocks::shown_name(&k).into(),
                        count: n.to_string().into(),
                        has_artwork: artwork.is_some(),
                        artwork: artwork.unwrap_or_default(),
                    }
                })
                .collect();
            lib.set_stocks(ModelRc::new(VecModel::from(stocks)));
            let stack: Vec<Image> = group
                .entries
                .iter()
                .take(3)
                .map(|e| s.thumbs.get(&s.tile_key(e)).unwrap_or_default())
                .collect();
            lib.set_stack(ModelRc::new(VecModel::from(stack)));
            let key = format!("project {}", group.id);
            if s.org.info_loaded.as_deref() != Some(key.as_str()) {
                lib.set_description(group.project.description.clone().into());
                s.org.info_loaded = Some(key);
            }
            return false;
        }
        if s.trash_shown() {
            let (count, key) = oni_trash::inspector(s.org.trashed.len(), s.trash_picks.selection.len());
            lib.set_roll_unmeasured(false);
            lib.set_info_kind(crate::InfoKind::Trash);
            lib.set_info_title(tr("ONI Trash").into());
            lib.set_trash_count(count.into());
            lib.set_trash_key(key.into());
            s.org.info_loaded = None;
            return false;
        }
        // Nothing picked since a click on the empty room, or no roll stood on: the person's collection.
        if !s.shown_picks().selection.is_empty() {
            s.org.gear_shown = false;
        }
        let roll = s.roll().filter(|_| !s.org.gear_shown);
        let Some(roll) = roll else {
            lib.set_roll_unmeasured(false);
            lib.set_info_kind(crate::InfoKind::Collection);
            s.org.info_loaded = None;
            return false;
        };
        let film = &roll.film;
        lib.set_info_kind(crate::InfoKind::Roll);
        lib.set_info_title(film.name.clone().into());
        // `heroStock`: the stock a hand picked, a line said so, else the first photo's mode's default, said so.
        let mode = roll.first.as_ref().and_then(|e| e.mode);
        // A digital folder's photos had no film to name.
        lib.set_roll_film(mode.is_none_or(|m| !m.is_digital()));
        lib.set_stock(roll_canister(film_stock(film.stock.as_deref()), mode));
        let default = default_date(&roll);
        lib.set_shot_date_set(film.shot_date.is_some());
        lib.set_shot_date_default(default.is_some());
        let key = format!("{} {:?} {:?} {:?} {:?}", roll.key(), film.shot_date, film.camera_body, film.lens, default);
        if s.org.info_loaded.as_deref() != Some(key.as_str()) {
            let [m, d, y] = date_fields(&roll);
            lib.set_month(m.into());
            lib.set_day(d.into());
            lib.set_year(y.into());
            lib.set_camera_body(film.camera_body.clone().unwrap_or_default().into());
            lib.set_roll_lens(film.lens.clone().unwrap_or_default().into());
            s.org.info_loaded = Some(key);
        }
        let frames_key = format!("{} {}", roll.key(), roll.paths.join("\n"));
        drop(s);
        let read = self.roll_frames(&frames_key, &roll.paths);
        let unmeasured = read.as_ref().is_some_and(|r| !r.measured);
        lib.set_roll_unmeasured(unmeasured);
        unmeasured && w.global::<crate::App>().get_gallery()
    }

    /// `updateRoll`, one gallery step whatever the field: a folder's marker, made by its first field
    /// written, with the dyes a stock picked names on its frames; else the film on every member.
    pub(in crate::app) fn update_roll(self: &Rc<Self>, label: &str, mutate: impl FnOnce(&mut Film)) {
        let Some(roll) = self.state.borrow().roll() else { return };
        self.update_roll_of(roll, label, mutate);
    }

    /// `stock` made the stock of the roll `path` lies in, the dyes it names on its frames, where it is another.
    pub(in crate::app) fn set_stock_of_roll_at(self: &Rc<Self>, path: &str, stock: &str) {
        let roll = self.state.borrow().roll_at(path).filter(|r| r.film.stock.as_deref() != Some(stock));
        if let Some(roll) = roll {
            self.update_roll_of(roll, tr("Set Film Stock"), |f| f.stock = Some(stock.to_string()));
        }
    }

    pub(super) fn update_roll_of(self: &Rc<Self>, roll: Roll, label: &str, mutate: impl FnOnce(&mut Film)) {
        let mut film = roll.film.clone();
        mutate(&mut film);
        if film != roll.film {
            // A stock picked is written on every frame: one step with the marker.
            let named = film.stock.clone().filter(|k| film.stock != roll.film.stock && dye_set(k).is_some());
            match roll.marker {
                Some(folder) => {
                    let members = if named.is_some() { self.state.borrow().folder_frames(&folder) } else { Vec::new() };
                    let marker = Marker { before: oni_library::folders::roll(&folder), folder, after: Some(film) };
                    self.gesture_as(label, &members, |store| store.lay_roll(&members, Some(marker), |s| roll_card::dyed(s, named.as_deref()), label));
                }
                None => {
                    let frames = roll.paths;
                    let lay = |s: &mut oni_settings::PipelineSettings| {
                        s.film = Some(film.clone());
                        roll_card::dyed(s, named.as_deref());
                    };
                    self.gesture_as(label, &frames, |store| store.lay_roll(&frames, None, lay, label));
                }
            }
        }
        self.state.borrow_mut().org.info_loaded = None;
        self.publish_info();
    }

    /// Which roll or project the sidebar shows, so a draft typed for one never lands on another.
    fn info_subject(&self) -> Option<String> {
        let s = self.state.borrow();
        if s.org.projects_surface {
            return s.project_group().map(|g| format!("project {}", g.id));
        }
        s.roll().map(|r| r.key())
    }

    pub(in crate::app) fn title_edited(&self, draft: &str) {
        let subject = self.info_subject().filter(|_| !draft.is_empty());
        self.state.borrow_mut().org.title_draft = subject.map(|on| (on, draft.to_string()));
    }

    /// What the sidebar's fields hold and never committed, written before a scene hides them: a
    /// field destroyed with the focus never says it was left. One step for the roll's fields.
    pub(in crate::app) fn commit_info_drafts(self: &Rc<Self>) {
        // A disk gesture under way refuses the roll's write, so the drafts stay in their fields.
        if self.state.borrow().org.disk_busy.is_some() {
            return;
        }
        let Some(w) = self.window() else { return };
        let lib = w.global::<Library>();
        let subject = self.info_subject();
        let draft = self.state.borrow_mut().org.title_draft.take();
        let title = draft.filter(|(on, _)| Some(on) == subject.as_ref()).map(|(_, t)| t);
        if self.state.borrow().org.projects_surface {
            if lib.get_info_kind() == crate::InfoKind::Project {
                self.description_committed(&lib.get_description());
            }
            if let Some(title) = title {
                self.title_committed(&title);
            }
            return;
        }
        let Some(roll) = self.state.borrow().roll().filter(|_| lib.get_info_kind() == crate::InfoKind::Roll) else { return };
        let mut film = roll.film.clone();
        if let Some(name) = title.and_then(|t| picking::named(&t, &film.name)) {
            film.name = name;
        }
        let body = lib.get_camera_body().trim().to_string();
        if body != film.camera_body.clone().unwrap_or_default() {
            film.camera_body = (!body.is_empty()).then_some(body);
        }
        let lens = lib.get_roll_lens().trim().to_string();
        if lens != film.lens.clone().unwrap_or_default() {
            film.lens = (!lens.is_empty()).then_some(lens);
        }
        let typed = [lib.get_month(), lib.get_day(), lib.get_year()];
        let typed = typed.each_ref().map(|t| t.as_str());
        if !as_shown(&roll, typed)
            && let Some(date) = spelled(typed)
        {
            film.shot_date = Some(date);
        }
        if film == roll.film {
            return;
        }
        let label = if film.name != roll.film.name {
            tr("Rename Roll")
        } else if film.camera_body != roll.film.camera_body {
            tr("Set Camera Body")
        } else if film.lens != roll.film.lens {
            tr("Set Lens")
        } else {
            tr("Set Shot Date")
        };
        self.update_roll(label, |f| *f = film);
    }

    pub(in crate::app) fn title_committed(self: &Rc<Self>, draft: &str) {
        self.state.borrow_mut().org.title_draft = None;
        if self.state.borrow().org.projects_surface {
            let renamed = {
                let mut s = self.state.borrow_mut();
                let Some(group) = s.project_group() else { return };
                let Some(name) = picking::named(draft, &group.project.name) else { return };
                project::rename(&mut s.org.projects, group.id, &name)
            };
            if renamed {
                self.save_projects();
                self.lay_grid();
            }
            return;
        }
        let Some(roll) = self.state.borrow().roll() else { return };
        let Some(name) = picking::named(draft, &roll.film.name) else { return };
        self.update_roll(tr("Rename Roll"), |f| f.name = name);
    }

    /// `DateFields.commit`, on Return or as the focus leaves: the fields as they were shown write
    /// nothing, so a focus passing through never turns the default into a date of the roll's own.
    pub(in crate::app) fn shot_date_committed(self: &Rc<Self>, month: &str, day: &str, year: &str) {
        let Some(roll) = self.state.borrow().roll() else { return };
        let typed = [month, day, year];
        if as_shown(&roll, typed) {
            return;
        }
        match spelled(typed) {
            Some(date) => self.update_roll(tr("Set Shot Date"), |f| f.shot_date = Some(date)),
            None => {
                self.state.borrow_mut().org.info_loaded = None;
                self.publish_info();
            }
        }
    }

    pub(in crate::app) fn shot_date_cleared(self: &Rc<Self>) {
        self.update_roll(tr("Set Shot Date"), |f| f.shot_date = None);
    }

    /// Written on Return or when the focus leaves: each keystroke would rewrite the whole roll.
    pub(in crate::app) fn camera_body_committed(self: &Rc<Self>, draft: &str) {
        let wanted = draft.trim().to_string();
        self.note_gear(oni_library::collection::Gear::Body, &wanted);
        let Some(roll) = self.state.borrow().roll() else { return };
        if wanted == roll.film.camera_body.clone().unwrap_or_default() {
            return;
        }
        self.update_roll(tr("Set Camera Body"), |f| f.camera_body = (!wanted.is_empty()).then_some(wanted));
    }

    /// The roll's lens, written as its body is.
    pub(in crate::app) fn roll_lens_committed(self: &Rc<Self>, draft: &str) {
        let wanted = draft.trim().to_string();
        self.note_gear(oni_library::collection::Gear::Lens, &wanted);
        let Some(roll) = self.state.borrow().roll() else { return };
        if wanted == roll.film.lens.clone().unwrap_or_default() {
            return;
        }
        self.update_roll(tr("Set Lens"), |f| f.lens = (!wanted.is_empty()).then_some(wanted));
    }

    pub(in crate::app) fn description_committed(self: &Rc<Self>, text: &str) {
        let set = {
            let mut s = self.state.borrow_mut();
            let Some(group) = s.project_group() else { return };
            if group.project.description == text {
                return;
            }
            project::set_description(&mut s.org.projects, group.id, text)
        };
        if set {
            self.save_projects();
        }
    }
}

/// The first photo's capture, shown while the roll has no date of its own.
fn default_date(roll: &Roll) -> Option<Date> {
    if roll.film.shot_date.is_none() { roll.first.as_ref().and_then(|e| e.captured_at) } else { None }
}

/// The month, day and year the date fields show for `roll`.
fn date_fields(roll: &Roll) -> [String; 3] {
    let (y, m, d) = oni_library::info::ymd(roll.film.shot_date.or(default_date(roll)).unwrap_or_else(Date::now));
    [m.to_string(), d.to_string(), y.to_string()]
}

/// The month, day and year still as `date_fields` laid them, which no hand typed over.
fn as_shown(roll: &Roll, typed: [&str; 3]) -> bool {
    typed.iter().zip(date_fields(roll)).all(|(t, shown)| t.trim() == shown)
}

/// The date the fields spell: month and year must read as numbers, the day falls back on the first.
fn spelled([month, day, year]: [&str; 3]) -> Option<Date> {
    match (month.trim().parse::<u32>(), year.trim().parse::<i32>()) {
        (Ok(m), Ok(y)) => oni_library::info::made(y, m, day.trim().parse().unwrap_or(1)),
        _ => None,
    }
}

/// `heroStock`: a roll's stock as its hero shows it, the one a hand picked, a line said so, else its first photo's
/// mode's default, said so; with no stock nor mode to name, the generic negative's canister and no name.
pub(in crate::app) fn roll_canister(explicit: Option<FilmStockKind>, mode: Option<ConversionMode>) -> crate::Canister {
    let fallback = mode.and_then(|m| film_stock(default_stock_id(m)));
    match (explicit, fallback, mode) {
        (Some(k), _, _) => crate::stocks::canister(Some(k), crate::stocks::unspecified(&k).to_string()),
        (None, Some(k), Some(m)) => crate::stocks::canister(Some(k), tr!("Default, from this roll's {mode} mode", mode = crate::app::roll_tab::mode_name(m))),
        _ => crate::stocks::canister(None, tr("No film stock set").to_string()),
    }
}
