//! The sidecar writes off the interface thread: one writer a volume lays them, and its answers come back here to say a
//! refusal, a retry's end and to let a close that waits for them go on.

use crate::editor::reader;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::Context;
use oni_core::EditorStore;
use oni_core::store::Heard;
use oni_i18n::tr;
use oni_library::navigator::Computer;
use oni_settings::sidecar::writer::Writer;

/// `store`'s sidecars written from now on by a writer a volume, its answers heard on the studio's thread as they come.
pub fn attach(store: &mut EditorStore, cx: &mut Context<Studio>) {
    let (told, mut heard) = futures::channel::mpsc::unbounded::<()>();
    let computer = Computer::system();
    let writer = Writer::new(move |original| computer.volume_root(&original.to_string_lossy()), move || drop(told.unbounded_send(())));
    store.attach_writer(writer);
    cx.spawn(async move |studio, cx| {
        while heard.next().await.is_some() {
            // A burst of answers is heard once.
            while heard.try_recv().is_ok() {}
            if studio.update(cx, |s, cx| s.sidecars_answered(cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}

impl Studio {
    /// What the writer's answers said laid on the window: the open photo's refusal told, a retry's end said, a close
    /// that waits on the writes decided again.
    pub fn sidecars_answered(&mut self, cx: &mut Context<Self>) {
        let heard = self.store.take_heard();
        if heard == Heard::default() {
            return;
        }
        if let Some(refused) = &heard.refused {
            self.say_in_status(reader::said(refused), cx);
        }
        if let Some(asked) = heard.retried {
            self.retry_answered(asked, cx);
        }
        self.close_goes_on(cx);
        cx.notify();
    }

    /// A retry of the kept edits answered whole: said saved once none is kept, else the first refusal said where the
    /// hand asked it.
    fn retry_answered(&mut self, asked: bool, cx: &mut Context<Self>) {
        match self.store.unsaved().first() {
            None => {
                self.converting.kept_for_now.clear();
                self.say_in_status(tr("The kept edits are saved."), cx);
            }
            Some(kept) if asked => {
                let refused = kept.message.clone();
                self.say_in_status(refused, cx);
            }
            Some(_) => {}
        }
    }
}
