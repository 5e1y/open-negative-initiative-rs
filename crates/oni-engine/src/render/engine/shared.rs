//! The engine every thread shares: its gate, the threads waiting on it, and what is laid on the GPU beside it.

use super::*;

/// The engine every thread shares.
#[derive(Clone)]
pub struct Shared(pub(super) Arc<Gated>);

pub(crate) struct Gated {
    pub(super) engine: Mutex<Engine>,
    /// The threads waiting for the engine, which a background job gives way to between its steps.
    pub(super) wanted: std::sync::atomic::AtomicUsize,
    pub(super) uploader: oni_graph::Uploader,
}

/// The engine, locked by one thread.
pub struct EngineGuard<'a>(MutexGuard<'a, Engine>);

impl Deref for EngineGuard<'_> {
    type Target = Engine;
    fn deref(&self) -> &Engine {
        &self.0
    }
}

impl DerefMut for EngineGuard<'_> {
    fn deref_mut(&mut self) -> &mut Engine {
        &mut self.0
    }
}

impl Shared {
    /// Waits for the engine; the gate is passed at each submission, so a reconfigure waits one, never a whole render.
    pub fn lock(&self) -> Result<EngineGuard<'_>, String> {
        let _wait = oni_settings::waits::wait("Shared::lock");
        self.0.wanted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let locked = self.0.engine.lock();
        self.0.wanted.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        // A panic under the lock leaves only views and caches half written, all derived: they are forgotten and the
        // next render starts from the negative, so one failed frame never disables every later render.
        Ok(EngineGuard(locked.unwrap_or_else(|poisoned| {
            let mut engine = poisoned.into_inner();
            engine.trim();
            self.0.engine.clear_poison();
            crate::timing::line("engine: a render panicked; its views are forgotten");
            engine
        })))
    }

    /// Waits until no other thread waits for the engine: the mutex is not fair, and a job relocking at
    /// once would keep the window waiting for all its steps.
    pub(crate) fn give_way(&self) {
        while self.0.wanted.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The decode laid on the GPU beside the engine, band by band through the gate: a 24 MP upload
    /// holds the engine about 100 ms, which every render asked meanwhile would wait.
    pub fn upload(&self, l: &Linear) -> Result<Source, String> {
        self.0.uploader.upload(l.width as u32, l.height as u32, &l.pixels).map_err(|e| e.to_string())
    }

    /// `upload` of a decode held as its file gives it, turned into floats a band at a time as the GPU takes them.
    pub fn upload_held(&self, frame: &oni_decode::Frame) -> Result<Source, String> {
        let rows = |from: usize, out: &mut [[f32; 4]]| frame.read(from, out);
        self.0.uploader.upload_rows(frame.width as u32, frame.height as u32, &rows).map_err(|e| e.to_string())
    }

    /// `Engine::prepare` with the upload outside the engine.
    pub fn prepare(&self, decoded: Decoded) -> Result<Negative, String> {
        self.prepare_keeping(decoded).map(|(negative, _)| negative)
    }

    /// `prepare`, and the decode laid as it is when it was the frame's full resolution, so the full
    /// frame costs no second decode.
    pub(crate) fn prepare_keeping(&self, decoded: Decoded) -> Result<(Negative, Option<Source>), String> {
        let source = self.upload(&decoded.linear)?;
        let (w, h) = (decoded.linear.width, decoded.linear.height);
        drop(decoded.linear);
        let full = (w as f64 == decoded.full_width).then(|| source.clone());
        Ok((self.lock()?.reduce(source, (w, h), (decoded.full_width, decoded.undeclared, decoded.seed))?, full))
    }

    /// A frame's full-resolution decode laid on the GPU as it is, for a zoom past the preview.
    pub fn full(&self, decoded: Decoded) -> Result<Source, String> {
        self.upload(&decoded.linear)
    }

    /// An engine of its own on this one's device, reading the same masks and patches: a long job renders beside the
    /// editor, whose renders then wait one submission, never a whole frame. A kernel either compiled serves both.
    pub fn apart(&self) -> Result<Shared, String> {
        let (graph, support, caches) = {
            let e = self.lock()?;
            (e.graph.beside(), e.support.clone(), e.caches.clone())
        };
        let mut engine = Engine::with(graph);
        engine.support = support;
        engine.caches = caches;
        engine.graph.idle_budget(READER_IDLE);
        Ok(Engine::gated(engine))
    }
}
