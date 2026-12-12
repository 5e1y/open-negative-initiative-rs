//! A run scripted by `ONI_STUDIO_STEPS`, for checks and benches: steps split by `;`, run once the window is
//! open and its folder read. `wait <ms>`, `until <prepared|landing|shown|dust|kit|exported|editing|written|tiles|healed|balanced> <ms at most>`, `edit`, `back`, `hundred`,
//! `walk <n>`, `set <parameter> <value>`, `pick <parameter> <key|none>`, `sweep <parameter> <from> <to> <notches>`, `select <i>…`, `export <file or folder>` (the photo shown or the selection, no
//! panel), `tab <name>`, `frame <handle 0-8> <dx> <dy>` (the armed frame's handle dragged that many points),
//! `choose <label>` (Crop's), `arm <id>` (`tools::Armed`), `press <x> <y>` and `stroke <x0> <y0> <x1> <y1>` (gestures
//! on the photo, in fractions of the frame shown, while the pick or the brush is armed), `pass` (Skip the Film Base), `reset`,
//! `reset-block <block>`, `brush <px>`, `fold <block>`, `copy`, `paste`, `zoom <±1>`, `point <x> <y>` (the
//! pointer on the canvas, in fractions of it), `stocks`, `stock <key>`, `stop-export`, `medal <0-3>`,
//! `window-drag <handle 0-8> <dx> <dy>` and `window-show <±n>` (Prepare's window step), `undo`, `redo` (the
//! gallery's), `filter` (⌃L), `unlay <i>` (De-dust's correction taken away), `photo-flat <on|off|take|path>`
//! (the open photo's flat-field), `reset-roll` and `new-roll` (unasked), `join-roll`, `keys <stroke>`, `menu <action>`
//! (a menu item by its action's name), `project <verb> [arg]` (`Studio::project_step`), `dng <verb>`, `kit <verb> [arg]`,
//! `state <file>` (the studio's state as JSON, for a check), `folder <path>`, `detect`, `remove-found`, `sensitivity <0-1>` (Auto De-dust), `flat
//! <scanner|camera|passes|shift|on|off|take>` (Prepare's Digitised with and Flat-field), `preset-save` (Save a Preset's sheet), `preset
//! <i>`, `preset-hover <i or none>`, `prepare <negative|positive|bw|digital>`, `shot <png>`, `quit`.
//! `ONI_STUDIO_SHOT` alone stands for `wait 800; shot <png>`, `ONI_STUDIO_QUIT=1` adding `quit`. `compare`
//! turns Compare Before/After on and off, `split <fraction>` lays its split. `balance <choice> <0 Each|1
//! Average>` balances the selection the editor opened from, unasked; `auto <id>` presses an automation's key on the
//! open photo, `balance.neutral` or `lighting.auto-white`; `slow-drive <ms>` holds every file written that long, 0 none. `flat-apply` writes the open photo's
//! flat-field on the rest of the selection. `history-column` shows or hides the history column, `pin` keeps the
//! state shown as a version or forgets the one it stands on, `step <i> [add]` presses the column's i-th edit
//! from the top and `version <i> [add]`, a version, `add` comparing it with the key chosen before. `info
//! <name|body|lens|month|day|year> <text>` types the gallery's Info field and commits it, `focus-info <which>`
//! gives that field the keys, `stroke <key> [n]` presses a key where the keys are, n times, `type <words>` types them there, `hit <key>` presses and lets it go there, and `live <action>` notes
//! whether that menu item stands live. `slide <id> <points> [alt]` drags a
//! slider's knob that far, a point at a time, and `scroll-on <id> <along> <points|lines>` scrolls along it once;
//! `scroll <probe> <points>` turns the wheel once over the element probed so, that many points down (up below 0).
//! `export-sheet` opens or
//! closes the export's sheet and `export-set
//! <as|preset|format|space|hdr|zip|profile|colour-only|papers|maker|install-paper|uninstall-paper> <index>` or
//! `export-set <size|quality|artist|copyright|preset-name|paper-filter> <text>` sets it, `export-set
//! <save-preset|rename-preset|remove-preset> 0` saves, renames or removes a preset of the person's, `export-set
//! load <file>` loads an ICC profile as Load a Profile… does, `export-set answer <file, folder or none>` answers the
//! panel the export's key asked. `wrapped 0` opens WRAPPED, `wrapped <n>` moves it
//! n scenes, `wrapped-clock <ms>` holds its clock that long after its last move (`run` lets it go).
//! `click <probe> <x> <y> [n] [shift] [cmd] [ctrl]` clicks the element probed under that name, at fractions of it, the n-th of a run. `welcome`
//! opens the welcome, its gifts wrapped. `presets` opens Edit Presets…, `preset-name <name>` names the preset
//! saved or picked, `log` shows the Diagnostic Log. `nav <folder name>` presses the library column's row of that name
//! (`library` its heading) and `nav-fold <folder name>` its chevron. `mouse <x> <y> <x2> <y2>` drags a press
//! across the canvas, in fractions of it, through the system's own mouse events, and `viewport` writes the
//! canvas's viewport to stderr. `hold-on <probe> <x0> <y0> <x1> <y1>` presses and drags as `drag-on` without letting
//! go, and `let-go` lets the button go where the pointer is.
//! `tap <i> [shift] [cmd] [ctrl]` presses photo `i`'s tile with those keys held.

use std::path::PathBuf;

pub enum Step {
    Wait(u64),
    /// A choice's entry laid by its key, `none` for the entry that has none (ONI Flat on Paper).
    Pick(String, Option<String>),
    /// Waits until `Studio::reached` says so, at most that many milliseconds.
    Until(String, u64),
    Edit,
    Back,
    Hundred,
    Walk(isize),
    Set(String, f32),
    Sweep(String, f32, f32, u32),
    Export(PathBuf),
    Select(Vec<usize>),
    /// A press on photo `i`'s tile as the hand's, held with ⇧ (`shift`), ⌘ (`cmd`) or ⌃ (`ctrl`).
    Tap(usize, gpui::Modifiers),
    Tab(oni_params::Tab),
    Frame(i32, f32, f32),
    Choose(String),
    Reset,
    ResetBlock(String),
    Brush(f64),
    Fold(String),
    Copy,
    Paste,
    Zoom(i32),
    Prepare(oni_settings::ConversionMode),
    Stock(String),
    Stocks,
    StopExport,
    Medal(String),
    WindowDrag(i32, f32, f32),
    WindowShow(isize),
    Filter,
    Unlay(usize),
    ResetRoll,
    NewRoll,
    TrashView,
    SlowDrive(u64),
    Compare,
    HistoryColumn,
    Info(String, String),
    Slide(String, f32, bool),
    ScrollOn(String, f32, bool),
    Scroll(String, f32),
    /// A number typed over a slider's value, as a click on its figure opens it.
    Value(String, String),
    /// A Per-Channel Levels handle of a channel laid at a share of its track, or at its rest.
    Levels(usize, String, Option<f32>),
    /// A press on a Curves tab's plot at a share across and up, adding a point or taking the one there.
    Curve(usize, f64, f64),
    /// A saturation point raised to a share of its plot.
    Saturation(usize, f64),
    /// A Colour Mixer band's hue, saturation or luminance laid at a share of its slider.
    Mixer(usize, usize, f32),
    FocusInfo(String),
    /// A key pressed where the focus lies, that many times in a row.
    Stroke(String, usize),
    /// Words typed where the focus lies, as an input method commits them.
    Type(String),
    /// A key pressed and let go where the focus lies.
    Hit(String),
    /// Whether a menu item stands live, the focus left where it is.
    Live(String),
    /// A press dragged from one probed element to another and released there.
    Drop(String, String),
    /// A menu asked by a right click: `tile <i>`, `folder <name>`, or `pick <n>`.
    Context(String, String),
    ExportSheet,
    /// WRAPPED opened at 0, else moved that many scenes.
    Wrapped(isize),
    /// WRAPPED's clock held that many milliseconds after its last move, or let run.
    WrappedClock(Option<u64>),
    Welcome,
    /// Every photo of the ONI Trash restored, unasked.
    RestoreAll,
    /// The version's picture shown as at a launch a person makes.
    Starter,
    Presets,
    Log,
    PresetName(String),
    /// A press on the element probed as the name, at fractions of its size, the system counting it the click'th, with
    /// those keys held.
    Click(String, (f32, f32), usize, gpui::Modifiers),
    /// A press on the element probed as the name, dragged between two fractions of its size.
    DragOn(String, (f32, f32), (f32, f32)),
    /// The same press dragged, held there until a `LetGo`.
    HoldOn(String, (f32, f32), (f32, f32)),
    LetGo,
    /// The pointer resting on the element probed as its name, at fractions of its size.
    Hover(String, (f32, f32)),
    Nav(String, bool),
    Mouse((f32, f32), (f32, f32)),
    Viewport,
    /// The window resized to a width and a height in points.
    Size(f32, f32),
    ExportSet(String, String),
    Pin,
    EditKey(usize, bool),
    VersionKey(usize, bool),
    FlatApply,
    Balance(String, usize),
    Auto(String),
    Split(f32),
    Setting(String, usize),
    Settings,
    JoinRoll,
    Keys(String),
    Menu(String),
    Project(String, String),
    /// The conversion of Nikon High Efficiency RAW: `offer`, `folder`, `install`, `keep-dngs`, `keep-both`, `close`.
    Dng(String),
    /// The studio's state written for a check (`Studio::write_state`).
    State(PathBuf),
    /// The Kit on The Lens DB (`Studio::kit_step`).
    Kit(String, String),
    Folder(String),
    /// `finder <path>…`: files dropped from the Finder on the window.
    Finder(Vec<PathBuf>),
    PhotoFlat(String),
    Detect,
    RemoveFound,
    Sense(f32),
    Flat(String),
    Preset(Option<usize>, bool),
    History(bool),
    Arm(String),
    Gesture(Vec<(f64, f64)>),
    Point(f32, f32),
    Pass,
    Shot(PathBuf),
    Quit,
    /// What a close would ask, read without its window; `close cancel` answers its question Cancel.
    Close(bool),
    /// `close ask`: ⌘Q as the menu answers it, its question on the sheet or the app ending.
    CloseAsked,
}

/// The steps the environment asks for; a step it cannot read is said and left out.
pub fn asked() -> Vec<Step> {
    let mut steps: Vec<Step> = std::env::var("ONI_STUDIO_STEPS").unwrap_or_default().split(';').filter_map(read).collect();
    if let Some(path) = std::env::var_os("ONI_STUDIO_SHOT") {
        steps.extend([Step::Wait(800), Step::Shot(path.into())]);
    }
    if std::env::var("ONI_STUDIO_QUIT").is_ok_and(|v| v == "1") {
        steps.push(Step::Quit);
    }
    steps
}

/// The keys a press holds, named after it: `shift`, `cmd`, `ctrl`.
fn held(keys: &[&str]) -> gpui::Modifiers {
    gpui::Modifiers { shift: keys.contains(&"shift"), platform: keys.contains(&"cmd"), control: keys.contains(&"ctrl"), ..Default::default() }
}

fn read(text: &str) -> Option<Step> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
    let step = match words.as_slice() {
        [] => return None,
        ["wait", ms] => ms.parse().ok().map(Step::Wait),
        ["pick", id, key] => Some(Step::Pick(id.to_string(), Some(key.to_string()).filter(|k| k != "none"))),
        ["until", what, ms] => ms.parse().ok().map(|ms| Step::Until(what.to_string(), ms)),
        ["edit"] => Some(Step::Edit),
        ["back"] => Some(Step::Back),
        ["hundred"] => Some(Step::Hundred),
        ["walk", n] => n.parse().ok().map(Step::Walk),
        ["set", id, _] => number(2).map(|v| Step::Set(id.to_string(), v)),
        ["sweep", id, _, _, n] => number(2).zip(number(3)).zip(n.parse().ok()).map(|((a, b), n)| Step::Sweep(id.to_string(), a, b, n)),
        ["export", to] => Some(Step::Export(PathBuf::from(to))),
        ["select", ..] => Some(Step::Select(words[1..].iter().filter_map(|w| w.parse().ok()).collect())),
        ["tap", i, keys @ ..] => i.parse().ok().map(|i| Step::Tap(i, held(keys))),
        ["tab", name] => oni_params::Tab::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(name)).map(Step::Tab),
        ["frame", h, _, _] => h.parse().ok().zip(number(2).zip(number(3))).map(|(h, (dx, dy))| Step::Frame(h, dx, dy)),
        ["choose", ..] => Some(Step::Choose(words[1..].join(" "))),
        ["reset"] => Some(Step::Reset),
        ["brush", by] => by.parse().ok().map(Step::Brush),
        ["fold", ..] => Some(Step::Fold(words[1..].join(" "))),
        ["copy"] => Some(Step::Copy),
        ["paste"] => Some(Step::Paste),
        ["zoom", by] => by.parse().ok().map(Step::Zoom),
        ["stock", id] => Some(Step::Stock(id.to_string())),
        ["stocks"] => Some(Step::Stocks),
        ["stop-export"] => Some(Step::StopExport),
        ["medal", n] => Some(Step::Medal(n.to_string())),
        ["window-drag", h, _, _] => h.parse().ok().zip(number(2).zip(number(3))).map(|(h, (dx, dy))| Step::WindowDrag(h, dx, dy)),
        ["window-show", n] => n.parse().ok().map(Step::WindowShow),
        ["filter"] => Some(Step::Filter),
        ["unlay", i] => i.parse().ok().map(Step::Unlay),
        ["detect"] => Some(Step::Detect),
        ["reset-roll"] => Some(Step::ResetRoll),
        ["new-roll"] => Some(Step::NewRoll),
        ["trash-view"] => Some(Step::TrashView),
        ["restore-all"] => Some(Step::RestoreAll),
        ["slow-drive", ms] => ms.parse().ok().map(Step::SlowDrive),
        ["compare"] => Some(Step::Compare),
        ["history-column"] => Some(Step::HistoryColumn),
        ["focus-info", which] => Some(Step::FocusInfo(which.to_string())),
        ["mouse", _, _, _, _] => (1..5).map(|i| words[i].parse().ok()).collect::<Option<Vec<f32>>>().map(|n| Step::Mouse((n[0], n[1]), (n[2], n[3]))),
        ["viewport"] => Some(Step::Viewport),
        ["size", w, h] => w.parse().ok().zip(h.parse().ok()).map(|(w, h)| Step::Size(w, h)),
        ["nav", name @ ..] => Some(Step::Nav(name.join(" "), false)),
        ["nav-fold", name @ ..] => Some(Step::Nav(name.join(" "), true)),
        ["export-sheet"] => Some(Step::ExportSheet),
        ["wrapped", by] => by.parse().ok().map(Step::Wrapped),
        ["wrapped-clock", "run"] => Some(Step::WrappedClock(None)),
        ["wrapped-clock", ms] => ms.parse().ok().map(|ms| Step::WrappedClock(Some(ms))),
        ["welcome"] => Some(Step::Welcome),
        ["starter"] => Some(Step::Starter),
        ["presets"] => Some(Step::Presets),
        ["log"] => Some(Step::Log),
        ["preset-name", name @ ..] => Some(Step::PresetName(name.join(" "))),
        ["drag-on", name, ..] if words.len() == 6 => {
            let n: Option<Vec<f32>> = words[2..].iter().map(|w| w.parse().ok()).collect();
            n.map(|n| Step::DragOn(name.to_string(), (n[0], n[1]), (n[2], n[3])))
        }
        ["hold-on", name, ..] if words.len() == 6 => {
            let n: Option<Vec<f32>> = words[2..].iter().map(|w| w.parse().ok()).collect();
            n.map(|n| Step::HoldOn(name.to_string(), (n[0], n[1]), (n[2], n[3])))
        }
        ["let-go"] => Some(Step::LetGo),
        ["click", name, x, y] => x.parse().ok().zip(y.parse().ok()).map(|at| Step::Click(name.to_string(), at, 1, gpui::Modifiers::default())),
        ["click", name, x, y, n, keys @ ..] => {
            let at = x.parse().ok().zip(y.parse().ok());
            at.zip(n.parse().ok()).map(|(at, n)| Step::Click(name.to_string(), at, n, held(keys)))
        }
        ["hover", name, x, y] => x.parse().ok().zip(y.parse().ok()).map(|at| Step::Hover(name.to_string(), at)),
        ["export-set", name, value @ ..] => Some(Step::ExportSet(name.to_string(), value.join(" "))),
        ["stroke", key] => Some(Step::Stroke(key.to_string(), 1)),
        ["type", words @ ..] => Some(Step::Type(words.join(" "))),
        ["hit", key] => Some(Step::Hit(key.to_string())),
        ["stroke", key, n] => n.parse().ok().map(|n| Step::Stroke(key.to_string(), n)),
        ["live", name] => Some(Step::Live(name.to_string())),
        ["curve", tab, x, y] => Some(Step::Curve(tab.parse().ok()?, x.parse().ok()?, y.parse().ok()?)),
        ["saturation", index, y] => Some(Step::Saturation(index.parse().ok()?, y.parse().ok()?)),
        ["mixer", band, field, at] => Some(Step::Mixer(band.parse().ok()?, field.parse().ok()?, at.parse().ok()?)),
        ["levels", tab, grip, at] => tab.parse().ok().map(|t| Step::Levels(t, grip.to_string(), at.parse().ok())),
        ["value", id, text @ ..] => Some(Step::Value(id.to_string(), text.join(" "))),
        ["info", which, text @ ..] => Some(Step::Info(which.to_string(), text.join(" "))),
        ["slide", id, by, alt @ ..] => by.parse().ok().map(|by| Step::Slide(id.to_string(), by, alt == ["alt"])),
        ["scroll", name, by] => by.parse().ok().map(|by| Step::Scroll(name.to_string(), by)),
        ["scroll-on", id, along, how] => along.parse().ok().map(|a| Step::ScrollOn(id.to_string(), a, *how == "points")),
        ["pin"] => Some(Step::Pin),
        ["step", i, rest @ ..] => Some(Step::EditKey(i.parse().ok()?, rest == ["add"])),
        ["version", i, rest @ ..] => Some(Step::VersionKey(i.parse().ok()?, rest == ["add"])),
        ["flat-apply"] => Some(Step::FlatApply),
        ["auto", id] => Some(Step::Auto(id.to_string())),
        ["balance", auto, strategy] => Some(Step::Balance(auto.to_string(), strategy.parse().ok()?)),
        ["split", f] => f.parse().ok().map(Step::Split),
        ["settings"] => Some(Step::Settings),
        ["setting", name, i] => Some(Step::Setting(name.to_string(), i.parse().ok()?)),
        ["join-roll"] => Some(Step::JoinRoll),
        ["keys", keys] => Some(Step::Keys(keys.to_string())),
        ["menu", name] => Some(Step::Menu(name.to_string())),
        ["drop", from, to] => Some(Step::Drop(from.to_string(), to.to_string())),
        ["context", what, arg @ ..] => Some(Step::Context(what.to_string(), arg.join(" "))),
        ["project", verb, arg @ ..] => Some(Step::Project(verb.to_string(), arg.join(" "))),
        ["dng", verb] => Some(Step::Dng(verb.to_string())),
        ["state", file] => Some(Step::State(PathBuf::from(file))),
        ["kit", verb, arg @ ..] => Some(Step::Kit(verb.to_string(), arg.join(" "))),
        ["folder", path] => Some(Step::Folder(path.to_string())),
        ["finder", ..] => Some(Step::Finder(words[1..].iter().map(PathBuf::from).collect())),
        ["remove-found"] => Some(Step::RemoveFound),
        ["sensitivity", at] => at.parse().ok().map(Step::Sense),
        ["flat", what] => Some(Step::Flat(what.to_string())),
        ["photo-flat", ..] => Some(Step::PhotoFlat(words[1..].join(" "))),
        ["preset-save"] => Some(Step::Preset(None, true)),
        ["preset", n] => n.parse().ok().map(|n| Step::Preset(Some(n), true)),
        ["preset-hover", n] => Some(Step::Preset(n.parse().ok(), false)),
        ["undo"] => Some(Step::History(true)),
        ["redo"] => Some(Step::History(false)),
        ["prepare", film] => {
            use oni_settings::ConversionMode::*;
            [("negative", Negative), ("positive", Positive), ("bw", Monochrome), ("digital", Digital)].into_iter().find(|(n, _)| n == film).map(|(_, f)| Step::Prepare(f))
        }
        ["reset-block", ..] => Some(Step::ResetBlock(words[1..].join(" "))),
        ["arm", id] => Some(Step::Arm(id.to_string())),
        ["point", _, _] => number(1).zip(number(2)).map(|(x, y)| Step::Point(x, y)),
        ["press", _, _] => number(1).zip(number(2)).map(|(x, y)| Step::Gesture(vec![(f64::from(x), f64::from(y))])),
        ["stroke", _, _, _, _] => number(1).zip(number(2)).zip(number(3).zip(number(4))).map(|((x0, y0), (x1, y1))| {
            let at = |t: f32| (f64::from(x0 + (x1 - x0) * t), f64::from(y0 + (y1 - y0) * t));
            Step::Gesture((0..=40).map(|i| at(i as f32 / 40.0)).collect())
        }),
        ["pass"] => Some(Step::Pass),
        ["shot", path] => Some(Step::Shot(PathBuf::from(path))),
        ["quit"] => Some(Step::Quit),
        ["close"] => Some(Step::Close(false)),
        ["close", "cancel"] => Some(Step::Close(true)),
        ["close", "ask"] => Some(Step::CloseAsked),
        _ => None,
    };
    if step.is_none() {
        eprintln!("steps: “{}” is not a step", text.trim());
    }
    step
}
