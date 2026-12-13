//! The photos' marks read off the interface thread, every photo's once the listing changed or those a step touched,
//! the load bar saying so while they are read; the ONI Trash's own marks laid as its run wrote them.

use crate::gallery::Moves;
use crate::gallery::reading::Marks;
use crate::studio::Studio;
use gpui::Context;
use std::collections::{HashMap, HashSet};

impl Studio {
    /// The marks of the photos shown read again off this thread, laid unless the photos changed meanwhile.
    pub fn read_marks(&mut self, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        self.marks_asked(paths, cx, |this, paths, marks| {
            if this.paths != paths {
                return;
            }
            this.unprepared_laid(marks.unprepared);
            let g = &mut this.gallery;
            (g.medals, g.trashed, g.gear) = (marks.medals, marks.trashed, marks.gear);
            (g.seals, g.away, g.cloud, g.companions) = (marks.seals, marks.away, marks.cloud, marks.companions);
        });
    }

    /// The marks of the photos `touched` read again off this thread and laid over theirs, every other photo's kept.
    pub fn reread_marks(&mut self, touched: Vec<String>, cx: &mut Context<Self>) {
        if touched.is_empty() {
            return;
        }
        self.marks_asked(touched, cx, |this, touched, marks| {
            let at: HashMap<&str, usize> = this.paths.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
            let mut unprepared = this.prepare.unprepared.clone();
            for (k, i) in touched.iter().enumerate().filter_map(|(k, p)| Some((k, *at.get(p.as_str())?))) {
                unprepared.remove(&i);
                if marks.unprepared.contains(&k) {
                    unprepared.insert(i);
                }
            }
            this.unprepared_laid(unprepared);
            let out: HashSet<&String> = touched.iter().collect();
            let g = &mut this.gallery;
            g.trashed.retain(|p| !out.contains(p));
            g.seals.retain(|p, _| !out.contains(p));
            g.away.retain(|p, _| !out.contains(p));
            g.cloud.retain(|p| !out.contains(p));
            g.companions.retain(|p, _| !out.contains(p));
            g.medals.extend(marks.medals);
            g.trashed.extend(marks.trashed);
            g.gear.extend(marks.gear);
            g.seals.extend(marks.seals);
            g.away.extend(marks.away);
            g.cloud.extend(marks.cloud);
            g.companions.extend(marks.companions);
        });
    }

    /// `paths`' marks read off this thread and handed to `lay` as they land, the roll's column and the photos shown
    /// following them; the load bar counts the reads under way.
    fn marks_asked(&mut self, paths: Vec<String>, cx: &mut Context<Self>, lay: impl FnOnce(&mut Self, Vec<String>, Marks) + 'static) {
        let read = cx.background_executor().spawn(async move {
            let marks = Marks::of(&paths);
            (paths, marks)
        });
        self.loading.marks_began();
        cx.spawn(async move |this, cx| {
            let (paths, marks) = read.await;
            let _ = this.update(cx, |this, cx| {
                this.loading.marks_landed();
                lay(this, paths, marks);
                this.info_stale();
                this.keep_on_shown(Moves::NONE);
                cx.notify();
            });
        })
        .detach();
    }

    /// The ONI Trash's marks its run wrote on `done`, laid at once: `marked`, they hide from the folder's view, else they
    /// come back to it.
    pub(crate) fn trash_marked(&mut self, done: &[String], marked: bool) {
        let trashed = &mut self.gallery.trashed;
        match marked {
            true => trashed.extend(done.iter().cloned()),
            false => {
                let back: HashSet<&String> = done.iter().collect();
                trashed.retain(|p| !back.contains(p));
            }
        }
        self.info_stale();
        self.keep_on_shown(Moves::NONE);
    }
}
