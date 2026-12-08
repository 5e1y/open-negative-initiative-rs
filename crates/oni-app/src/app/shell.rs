//! `Shell`: the window and its controller, as `main` and the checks build and drive them.

use super::*;

mod launch_sheets;
mod migrating;

pub(in crate::app) use launch_sheets::LaunchSheet;

impl Shell {
    /// The window over `engine`, whose device the canvas's texture must share when Slint draws on wgpu.
    pub fn new(store: EditorStore, engine: Shared, options: Options) -> Result<Shell, slint::PlatformError> {
        Self::with_window(MainWindow::new()?, store, engine, options)
    }

    /// `new` on a window already built: the shell stands, then rises, its steps run in a row.
    pub fn with_window(window: MainWindow, store: EditorStore, engine: Shared, options: Options) -> Result<Shell, slint::PlatformError> {
        crate::appearance::choose(crate::appearance::Appearance::kept(&Preferences::load(&options.support)));
        crate::appearance::lay(&window);
        let shell = Self::standing(window, store, engine, options)?;
        for step in shell.rising() {
            step.run();
        }
        Ok(shell)
    }

    /// The shell's state and controller on a window already built, each part's time in the log;
    /// `rising` then wires and lays out the window, a step each the starter names.
    pub fn standing(window: MainWindow, mut store: EditorStore, engine: Shared, options: Options) -> Result<Shell, slint::PlatformError> {
        // The thread the window runs on, its waits counted in debug and test builds (`oni_settings::waits`).
        oni_settings::waits::mark(oni_settings::waits::Mode::Count);
        // An edit's writes on the rest of its roll run off the window, one at a time (`Ctl::rolls_off`).
        store.defer_roll_writes();
        // Every sidecar write leaves this thread, one writer a volume.
        let volumes = options.computer.clone();
        store.attach_writer(oni_settings::sidecar::writer::Writer::new(
            move |original| volumes.volume_root(&original.to_string_lossy()),
            || with_shell(|c| c.sidecars_answered()),
        ));
        let mut laps = crate::timing::Laps::new("boot: Building the app");
        crate::keycaps::serve(&window);
        crate::slider_track::serve(&window);
        window.global::<crate::Motion>().set_reduced((options.reduce_motion)());
        let caches = engine.lock().ok().and_then(|e| e.caches.clone());
        crate::measuring::set_folders(&options.support, caches);
        let worker = Worker::new(Box::new(engine.clone()), |done| match done {
            render @ Delivery::Render(_) => super::rendering::landed(render),
            other => with_shell(move |c| c.deliver(other)),
        });
        laps.lap("the render worker");
        let (device, queue) = engine.lock().map_err(slint::PlatformError::Other)?.device();
        engine.adopt().map_err(slint::PlatformError::Other)?;
        laps.lap("the canvas's device");
        let index_path = LibraryIndex::default_path(&options.caches);
        let painter: Painter = Arc::default();
        let previews: Arc<Mutex<Previews>> = Arc::default();
        let hands: Arc<AtomicUsize> = Arc::default();
        paint(painter.clone(), engine.clone(), previews.clone(), hands.clone(), options.support.clone(), options.screen);
        let disk = read_disk(options.support.clone(), options.screen);
        laps.lap("the painter and the disk's state");
        let keep = Preferences::load(&options.support).bool(preferences::KEEP_ZOOM).unwrap_or(false);
        crate::viewport::KEEP_ZOOM.store(keep, Ordering::Relaxed);
        let whole = Preferences::load(&options.support).bool(preferences::FULL_DECODE).unwrap_or(false);
        crate::render::FULL_DECODE.store(whole, Ordering::Relaxed);
        Preferences::load(&options.support).auto_modes().make_current();
        crate::language::speak(crate::language::chosen(&Preferences::load(&options.support)));
        laps.lap("the preferences and the language");
        // The index opens on its keeper's thread: this one hands it work and never waits on the file.
        let index = oni_library::index::Keeper::open(index_path.clone());
        let lines = options.computer.clone();
        let rereads = crate::library::Rereads::new(index, move |path| lines.volume_root(path));
        laps.lap("the library index");
        let kernel = display::Gpu::new(&device);
        laps.lap("the display kernel");
        let masks = crate::flat_fields::entries(&options.support);
        let nav = navigator::Nav::new(options.computer, options.identify, options.brought);
        let export = export_card::Card::new(&options.support);
        // Every render the editor shows goes through the export's proof, laid before any render.
        if let Ok(mut e) = engine.lock() {
            e.proof.wanted = Some(export.wanted.clone());
        }
        laps.lap("the flat fields, the navigator and the export card");
        let state = State {
            store,
            screen: options.screen,
            archive: None,
            order: Vec::new(),
            fingerprints: HashMap::new(),
            folder: None,
            heading: None,
            preferences: Preferences::load(&options.support),
            rereads,
            index_path,
            reads: Default::default(),
            folder_turns: Default::default(),
            opening: None,
            filter: Default::default(),
            painter,
            disk,
            asked: HashSet::new(),
            painted: (0, 0),
            creating: (0, 0),
            failed: HashSet::new(),
            drawing: 0,
            pending: None,
            muted: Preferences::load(&options.support).bool(preferences::SOUND_MUTED).unwrap_or(true),
            frame: None,
            picks: Default::default(),
            trash_picks: Default::default(),
            tree: Default::default(),
            project_tree: Default::default(),
            tree_centred: None,
            reveal: Default::default(),
            shelf: Default::default(),
            balancing: Default::default(),
            org: organising::Organising::new(options.browse, options.tldb, options.vault, &options.support),
            // A stored count off the ladder lands on its nearest rung.
            columns: Preferences::load(&options.support)
                .int(preferences::GALLERY_COLUMNS)
                .map_or(gallery::COLUMN_STEPS[2], |n| gallery::column_step(n.max(1) as usize, 0)),
            scroll: 0.0,
            grid: (0.0, 0.0),
            layout: Layout::new(&[], 6, 0.0, Metrics::GALLERY),
            visible: 0..0,
            thumbs: Memory::new(thumbnails::MEMORY_LIMIT),
            previews,
            hands,
            slides: Field::ALL.iter().map(|_| Slide::default()).collect(),
            arrivals: 0,
            histogram_dirty: false,
            last_change: None,
            published_revision: 0,
            quitting: false,
            stock_open: false,
            stock_current: None,
            stock_find: Default::default(),
            _stock_files: stock_files::start(&options.support),
            lit: None,
            menu_baked: false,
            masks,
            masking: masks::Masking::new(options.mask_picker, options.show_folder),
            status: String::new(),
            brush: Preferences::load(&options.support)
                .value(preferences::BRUSH_RADIUS)
                .and_then(serde_json::Value::as_f64)
                .map_or(oni_settings::frame::Correction::DEFAULT_RADIUS as f32, |r| r as f32),
            // No rendering notifier: Slint flushes femtovg before calling it, which empties femtovg's
            // pipeline cache, so every frame recompiled its pipelines (8 ms of the interface thread on Metal).
            gpu: Gpu {
                kernel,
                device,
                queue,
                target: None,
                before: None,
                current: None,
                reads_back: !options.canvas,
                seed: 0,
                screen: options.screen,
                counted_at: None,
            },
            renders: 0,
            opens: 0,
            opened_at: Instant::now(),
            notches: Notches::default(),
            moved_at: None,
            viewport: Viewport::default(),
            full_size: None,
            views: Notches::default(),
            building_full: None,
            near_done: Arc::default(),
            full_failed: HashSet::new(),
            befores: 0,
            dust: dedusting::Dust {
                next_number: 1,
                sensitivity: Preferences::load(&options.support).value(preferences::DUST_SENSITIVITY).and_then(serde_json::Value::as_f64).map_or(0.0, |v| v as f32),
                ..Default::default()
            },
            loupe: loupe::Held::default(),
            together: None,
            asks: Default::default(),
            grab: None,
            pinch: 1.0,
            framing_memory: None,
            down: Default::default(),
            route: crate::tabs::Route::default(),
            brush_start: None,
            brush_pressed_at: None,
            window_board: None,
            rename_request: None,
            tree_renaming: None,
            pasteboard: options.pasteboard,
            board_seen: None,
            screen_gamut: false,
            support: options.support.clone(),
            phone_offered: options.phone,
            phone: None,
            picker: options.picker,
            discard: options.discard,
            reporter: options.reporter,
            news_kept: HashSet::new(),
            help: super::help::Surfaces { console: None, welcome: None, manual: options.manual },
            nav,
            prepare: prepare::Roll::new(options.require_roll),
            updates: updates::Updates::new(options.updates),
            year: year::Year::default(),
        };
        let ctl = Rc::new(Ctl {
            window: window.as_weak(),
            state: RefCell::new(state),
            engine,
            worker,
            trailing: Field::ALL.iter().map(|_| Timer::default()).collect(),
            arrival: Timer::default(),
            pulse: Timer::default(),
            histogram_watch: Timer::default(),
            settle: Timer::default(),
            stripes: Timer::default(),
            scroll_idle: Timer::default(),
            editors: crate::editors::Shell::default(),
            refresher: Timer::default(),
            writer: Timer::default(),
            export: RefCell::new(export),
        });
        SHELL.with(|s| *s.borrow_mut() = Rc::downgrade(&ctl));
        laps.lap("the controller");
        Ok(Shell { window, ctl })
    }

    /// The window wired, its colours, the gallery laid out, the ONI Trash counted, the updates and the
    /// phone: a step each, in the order the shell has always taken them.
    pub fn rising(&self) -> Vec<crate::starter::Step> {
        use crate::starter::step;
        use oni_i18n::marked;
        let (c, w) = (self.ctl.clone(), self.window.as_weak());
        vec![
            step(marked("Wiring the interface"), {
                let (c, w) = (c.clone(), w.clone());
                move || {
                    if let Some(window) = w.upgrade() {
                        Ctl::wire(&c, &window);
                        Ctl::wire_export(&c, &window);
                    }
                    c.attach_export();
                }
            }),
            step(marked("Matching the screen's colours"), {
                let c = c.clone();
                move || c.restore_gamut()
            }),
            step(marked("Laying out the gallery"), {
                let (c, w) = (c.clone(), w.clone());
                move || {
                    // The app opens on the gallery; nothing opens in the editor until a hand asks.
                    if let Some(window) = w.upgrade() {
                        window.global::<App>().set_gallery(true);
                        window.global::<App>().set_dev(!crate::updates::stamped());
                    }
                    c.publish(true);
                    c.publish_bar();
                }
            }),
            step(marked("Counting the ONI Trash"), {
                let c = c.clone();
                // The ONI Trash counts the whole library before any folder opens.
                move || {
                    c.read_library();
                    c.publish_trash_rows();
                }
            }),
            step(marked("Checking for updates"), {
                let c = c.clone();
                move || c.start_updates()
            }),
            step(marked("Reconnecting the paired phone"), move || {
                let (offered, support) = {
                    let s = c.state.borrow();
                    (s.phone_offered, s.support.clone())
                };
                if let Some(window) = w.upgrade() {
                    window.global::<Pairing>().set_available(offered);
                }
                // A phone paired before finds the desktop listening again; nothing pairs until asked.
                if offered && phone::has_trusted(&support) {
                    c.start_phone();
                }
            }),
        ]
    }

    /// `openFolder`: the gallery on the folder, read through the index behind, its thumbnails
    /// drawn by the pass; nothing opens in the editor until a hand asks.
    pub fn open_folder(&self, folder: &Path) {
        self.ctl.open_folder(folder);
    }

    /// `add(_:)`: a folder opens; a file opens its folder, then itself in the editor once found.
    pub fn add(&self, path: &Path) {
        self.ctl.add(&[path.to_path_buf()]);
    }

    /// `add`, a folder named opening its first photo once read, for the bench; a file named opens itself.
    pub fn add_opening_first(&self, path: &Path) {
        self.ctl.add_opening_first(&[path.to_path_buf()]);
    }

    /// The launch's folder: the one last opened, else the first root of `roots.json`, else none.
    pub fn open_remembered(&self) -> bool {
        self.ctl.open_remembered()
    }

    /// The photo opened last prepared off the interface thread while the starter shows (`launch_ahead`).
    pub fn prepare_ahead(&self) {
        self.ctl.prepare_ahead();
    }

    /// The opened folder's first photo in the editor once read, for the bench.
    pub fn open_first_when_read(&self) {
        self.ctl.state.borrow_mut().opening.get_or_insert_with(String::new);
    }

    /// The sheets the launch owes, one at a time, never under a bench: the welcome once per edition, then
    /// the sidecars' new format said once.
    pub fn launch_sheets(&self) {
        self.ctl.launch_sheet_after(None);
    }

    /// The sweep over `caches`' indexes too, which never waits for a sheet.
    pub fn migrate(&self, caches: &Path) {
        self.ctl.tell_left();
        self.ctl.start_migration(Some(caches));
    }

    /// `offerWrapped()` at launch: December's summary, once a year, never under a bench.
    pub fn offer_wrapped(&self) {
        self.ctl.offer_wrapped_when_read();
    }

    /// The open frame's sidecar written, every write posted landed but on a disk that does not answer; the failure, if any.
    pub fn flush(&self) -> Option<String> {
        self.ctl.flush_landed()
    }

    /// What closing the window writes, for a quit that never closes it.
    pub fn last_writes(&self) -> Option<String> {
        self.ctl.last_writes()
    }

    /// The session's notch renders, for the line printed on exit.
    pub fn summary(&self) -> String {
        self.ctl.state.borrow().notches.summary(0, "session")
    }
}

impl Ctl {
    /// The open frame's settings as the process ends, never waiting on a gesture: the close, whatever asked it, waited for
    /// every write and gesture whose disk answers, or the hand let those of a silent disk go.
    pub fn last_writes(self: &Rc<Self>) -> Option<String> {
        let _flow = oni_settings::waits::flow("quit");
        // A gesture's landing handed back after the loop ended is laid, its step recorded.
        gestures::lay_due(self);
        // An export's frame under way lands whole, ledger included; the sweep stops within one file.
        self.export.borrow_mut().writer.ended_whole();
        migrating::stop_migration();
        // The journal's thread writes what it was handed before the process ends.
        let _ = year::journal_in(&self.state.borrow().support).read();
        let failure = self.flush_landed();
        // The rows handed to the index land too, but a read stuck on a disk that does not answer.
        let rereads = self.state.borrow().rereads.clone();
        rereads.drain(super::opening::UNANSWERED);
        failure
    }

    /// The open frame's settings posted, and every write posted landed or refused but on a disk that does not answer; the
    /// open frame's refusal, if any.
    fn flush_landed(&self) -> Option<String> {
        let failure = self.state.borrow_mut().store.flush();
        let writer = self.state.borrow().store.writer().cloned();
        if let Some(writer) = writer {
            writer.drain(super::opening::UNANSWERED);
        }
        failure.or_else(|| self.state.borrow_mut().store.take_heard().refused)
    }
}

impl Drop for Shell {
    /// The phone link stops with its window: its port is free for the next, and the phones hear it close.
    fn drop(&mut self) {
        if let Ok(mut s) = self.ctl.state.try_borrow_mut() {
            s.phone = None;
        }
    }
}
