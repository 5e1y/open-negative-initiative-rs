//! `ONI_BENCH=captures`: the steps of the script `ONI_SCRIPT` names, one a line, played through the app's own acts, callbacks
//! and pointer events, each `shot` taken off the window into `ONI_SHOTS` as `<name>.jpg`: the manual's captures, in any language.
//! `#` starts a comment; a word in double quotes may hold spaces. The steps and their words are in `captures/steps.rs`.

use super::*;

mod steps;

/// What a step says once played: done, still waiting on the app, or failed with its reason.
pub(super) enum Outcome {
    Done,
    Wait,
    Failed(String),
}

/// A step's words: split on spaces, a double-quoted run kept whole.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted) = (Vec::new(), String::new(), false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// How long a step may wait on the app before the script fails: a whole roll's measure fits in it.
const PATIENCE: Duration = Duration::from_secs(600);

pub(super) fn captures(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let script = std::env::var_os("ONI_SCRIPT").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let folder = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let lines: Vec<Vec<String>> = script.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(words).collect();
    let timer = Rc::new(Timer::default());
    let at = Cell::new(0usize);
    let since = Cell::new(Instant::now());
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let done = RefCell::new(Some(done));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let finish = |text: String| {
            held.stop();
            said.borrow_mut().push(text.clone());
            let _ = std::fs::write(folder.join("captures.log"), said.borrow().join("\n") + "\n");
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        let Some(line) = lines.get(at.get()) else {
            return finish(format!("captures: {} steps played", lines.len()));
        };
        let step = steps::Step { ctl: &ctl, w: &w, words: line, waited: since.get().elapsed(), folder: &folder, said: &said };
        match steps::play(&step) {
            Outcome::Done => {
                said.borrow_mut().push(format!("{:>4} {:>6} ms  {}", at.get() + 1, since.get().elapsed().as_millis(), line.join(" ")));
                // Written as it goes, so a script stuck on a step names it.
                let _ = std::fs::write(folder.join("captures.log"), said.borrow().join("\n") + "\n");
                at.set(at.get() + 1);
                since.set(Instant::now());
            }
            Outcome::Wait if since.get().elapsed() < PATIENCE => {}
            Outcome::Wait => finish(format!("captures: step {} waited too long: {}", at.get() + 1, line.join(" "))),
            Outcome::Failed(why) => finish(format!("captures: step {} failed: {} ({why})", at.get() + 1, line.join(" "))),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn a_quoted_run_is_one_word() {
        assert_eq!(words(r#"fold "More Colour Settings" open"#), ["fold", "More Colour Settings", "open"]);
        assert_eq!(words("  click 10  20 "), ["click", "10", "20"]);
        assert_ne!(words(r#"fold "More Colour" Settings"#).len(), 3, "twin: the quotes alone keep a run whole");
    }
}
