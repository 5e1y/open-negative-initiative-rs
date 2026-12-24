//! The photo the hand last asked: work done for any other is called off, a decode waiting for its place decoding
//! nothing and one under way stopped where LibRaw stands, so the photo the hand rests on opens next.

use oni_decode::Abandon;
use std::sync::{Arc, Mutex, PoisonError};

/// The photo asked last and the flag its work runs under; none before any photo is asked.
#[derive(Clone, Default)]
pub(crate) struct Asked(Arc<Mutex<Option<(u32, Abandon)>>>);

impl Asked {
    /// Photo `index` asked: the work for any other is called off; the same photo asked again keeps its work running.
    pub fn ask(&self, index: u32) -> Abandon {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((i, flag)) = asked.as_ref() {
            if *i == index {
                return flag.clone();
            }
            flag.abandon();
        }
        let flag = Abandon::default();
        *asked = Some((index, flag.clone()));
        flag
    }

    /// The photo asked last.
    pub fn last(&self) -> Option<u32> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|(i, _)| *i)
    }

    /// The flag an open of photo `index` runs under: the photo asked last, asked now when none is; already called off
    /// when another photo is asked, so an open overtaken before it starts reads nothing.
    pub fn open(&self, index: u32) -> Abandon {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match asked.as_ref() {
            Some((i, flag)) if *i == index => flag.clone(),
            Some(_) => called_off(),
            None => {
                let flag = Abandon::default();
                *asked = Some((index, flag.clone()));
                flag
            }
        }
    }

    /// An open of photo `index` refused, the photo `open` still open: it is asked again, unless another photo was asked
    /// since, so its frames keep painting.
    pub fn back(&self, index: u32, open: Option<u32>) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if asked.as_ref().is_some_and(|(i, _)| *i == index) && open != Some(index) {
            *asked = open.map(|o| (o, Abandon::default()));
        }
    }

    /// The flag work for photo `index` runs under: already called off when another photo is asked since.
    pub fn of(&self, index: u32) -> Abandon {
        let asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match asked.as_ref() {
            Some((i, flag)) if *i == index => flag.clone(),
            None => Abandon::default(),
            Some(_) => called_off(),
        }
    }
}

fn called_off() -> Abandon {
    let off = Abandon::default();
    off.abandon();
    off
}

/// The calling thread's decodes wanted while `flag` stands, until the value is dropped.
pub(crate) struct Watched;

impl Watched {
    pub fn by(flag: &Abandon) -> Watched {
        let wanted = flag.clone();
        oni_engine::decode_gate::only_while(move || !wanted.abandoned());
        oni_decode::watched_by(Some(flag.clone()));
        Watched
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        oni_decode::watched_by(None);
        oni_engine::decode_gate::only_while(|| true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_photo_asked_calls_the_work_off_and_the_same_one_keeps_it() {
        let asked = Asked::default();
        assert!(!asked.of(4).abandoned(), "nothing asked yet calls nothing off");
        let first = asked.ask(1);
        assert!(!asked.ask(1).abandoned() && !first.abandoned(), "the same photo asked again keeps its work");
        let second = asked.ask(2);
        assert!(first.abandoned(), "another photo asked calls the first's work off");
        assert!(!second.abandoned() && !asked.of(2).abandoned());
        // Twin: the photo left reads as called off, the photo asked does not.
        assert!(asked.of(1).abandoned());
    }

    #[test]
    fn an_open_runs_under_the_photo_asked_and_a_refused_one_gives_the_ask_back() {
        let asked = Asked::default();
        assert!(!asked.open(1).abandoned(), "nothing asked: the open asks its photo");
        asked.ask(2);
        assert!(asked.open(1).abandoned(), "overtaken before it starts, the open reads nothing");
        assert!(!asked.open(2).abandoned());
        // Photo 2 refused while photo 1 stays open: photo 1's frames paint again.
        asked.back(2, Some(1));
        assert!(!asked.of(1).abandoned() && asked.of(2).abandoned());
        // Twin: a photo asked since the refusal keeps its ask.
        asked.ask(3);
        asked.back(1, Some(1));
        asked.back(2, Some(1));
        assert!(!asked.of(3).abandoned() && asked.of(1).abandoned());
    }

    #[test]
    fn a_decode_for_a_photo_left_decodes_nothing_and_one_for_the_photo_asked_decodes() {
        let file = std::env::temp_dir().join(format!("oni-asked-{}.png", std::process::id()));
        image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([(x * 3) as u8, (y * 5) as u8, 90])).save(&file).unwrap();
        let decoding = |asked: &Asked, photo: u32| {
            let (flag, file) = (asked.of(photo), file.clone());
            std::thread::spawn(move || {
                let _watched = Watched::by(&flag);
                oni_engine::render::decode(&file, oni_engine::render::Reading::default())
            })
        };
        let asked = Asked::default();
        asked.ask(1);
        // Both places held: the decode waits for one, and the hand moves on meanwhile.
        let held = [oni_engine::decode_gate::slot(), oni_engine::decode_gate::slot()];
        let left = decoding(&asked, 1);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!left.is_finished(), "the decode waits for its place");
        asked.ask(2);
        drop(held);
        assert_eq!(left.join().unwrap().err().as_deref(), Some(""), "called off, it decodes nothing and says nothing");
        // Twin: the photo asked decodes.
        assert!(decoding(&asked, 2).join().unwrap().is_ok());
        let _ = std::fs::remove_file(&file);
    }
}
