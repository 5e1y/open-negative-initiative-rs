//! A photo the canvas cannot show for want of its original, said in the hand's words before any decode: its picture
//! left on the canvas under a card naming the cause, what to do and the two ways out, its sliders taking no hand.

use crate::library::converting::Failure;
use crate::studio::Studio;
use gpui::Context;
use oni_i18n::tr;
use oni_library::absence::{self, Absence};
use oni_library::navigator::Computer;
use oni_settings::frame::RgbPasses;
use std::path::Path;

/// Why the original at `path`, or one of its passes, cannot be shown, as the card says it with the nearest folder still
/// on the disk; none for a file left to its decode. Reads the disk.
pub fn looked(path: &str, passes: Option<&RgbPasses>) -> Option<Failure> {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (title, detail) = cause(&Computer::system(), Path::new(path), passes, &name)?;
    Some(Failure { path: path.to_string(), title, detail: Some(detail), folder: Some(absence::nearest_folder(path)), convertible: false })
}

/// The card's title and what to do for the first thing keeping `lead` off the canvas.
fn cause(computer: &Computer, lead: &Path, passes: Option<&RgbPasses>, name: &str) -> Option<(String, String)> {
    if let Some(a) = absence::absence(computer, lead) {
        return Some(said(&a, name));
    }
    let Some(p) = passes else {
        let format = oni_decode::unsupported_on(lead, oni_decode::route(lead))?;
        let detail = oni_i18n::tr!("ONI cannot read “{name}”. Convert it to TIFF or JPEG to edit it.", name = name);
        return Some((oni_i18n::tr!("Format not supported ({format})", format = format), detail));
    };
    let folder = lead.parent().unwrap_or(Path::new(""));
    let (channel, pass, a) = [&p.red, &p.green, &p.blue].into_iter().enumerate().find_map(|(i, n)| Some((i, n, absence::absence(computer, &folder.join(n))?)))?;
    let detail = match (channel, a == Absence::Empty) {
        (0, false) => oni_i18n::tr!("Its red pass “{pass}” is missing beside it.", pass = pass),
        (1, false) => oni_i18n::tr!("Its green pass “{pass}” is missing beside it.", pass = pass),
        (_, false) => oni_i18n::tr!("Its blue pass “{pass}” is missing beside it.", pass = pass),
        (0, true) => oni_i18n::tr!("Its red pass “{pass}” is empty (0 bytes).", pass = pass),
        (1, true) => oni_i18n::tr!("Its green pass “{pass}” is empty (0 bytes).", pass = pass),
        (_, true) => oni_i18n::tr!("Its blue pass “{pass}” is empty (0 bytes).", pass = pass),
    };
    Some((oni_i18n::tr!("“{name}” cannot be shown", name = name), detail))
}

/// The canvas's title for an original out of reach, then what to do about it.
fn said(a: &Absence, name: &str) -> (String, String) {
    match a {
        Absence::Unplugged { volume } => (
            oni_i18n::tr!("“{name}” cannot be found", name = name),
            oni_i18n::tr!("Its disk “{volume}” is not connected. Connect it to edit this photo; nothing was changed.", volume = volume),
        ),
        Absence::Gone => (oni_i18n::tr!("“{name}” cannot be found", name = name), tr("It was moved or deleted: its disk is here, the file is not.").to_string()),
        Absence::Denied => (
            oni_i18n::tr!("ONI has no access to “{name}”", name = name),
            tr("Allow ONI to read its folder in the system's privacy settings, then open it again.").to_string(),
        ),
        Absence::Empty => (oni_i18n::tr!("“{name}” is empty (0 bytes)", name = name), tr("An interrupted copy? Copy it again from its source.").to_string()),
        Absence::Unreadable(e) => (oni_i18n::tr!("“{name}” cannot be read", name = name), e.clone()),
    }
}

impl Studio {
    /// The open photo's original looked at off the interface thread as it opens, its card laid before any decode.
    pub fn look_absent(&mut self, cx: &mut Context<Self>) {
        self.converting.failure = None;
        let (path, passes) = (self.path().to_string(), self.settings().rgb_passes.clone());
        let looking = cx.background_executor().spawn(async move { looked(&path, passes.as_ref()) });
        cx.spawn(async move |this, cx| {
            let Some(f) = looking.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.editing && this.path() == f.path {
                    this.converting.failure = Some(f);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
