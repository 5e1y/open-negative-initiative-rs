//! The Kit's column, where the gallery picks no photo: The Lens DB offered while signed out, the browser awaited while a
//! sign-in runs, then the bodies and lenses kept, each with the photos that name it, its default and its removal.

use crate::ds::{self, Height, Told, Tone};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use crate::ds::theme::px;
use oni_engine::kit::words;
use oni_i18n::tr;
use oni_tldb::{Kind, Piece};
use std::cell::RefCell;
use std::sync::Arc;

impl Studio {
    /// The column, in the place of a roll's while no photo is picked.
    pub fn kit_column(&self, cx: &Context<Self>) -> AnyElement {
        let kit = &self.kit;
        let column = div().flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_MD));
        let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("My Kit"));
        let mut column = column.child(title);
        if kit.waiting() {
            let cancel = ds::key("kit-cancel-sign-in", tr("Cancel")).on_click(cx.listener(|s, _e, _w, cx| s.kit_cancel(cx)));
            column = column
                .child(ds::heading(tr("Finish in Your Browser")))
                .child(ds::caption(tr("Sign in to The Lens DB, then authorize ONI. A new account confirms its e-mail first: open the link on this computer, not on a phone. ONI waits 15 minutes.")))
                .child(div().child(cancel));
        } else if !kit.linked() {
            column = column.child(pitch(cx));
        } else {
            let search = ds::cap("kit-search", None, tr("Search Gear"), theme::KEYCAP, true).on_click(cx.listener(|s, _e, w, cx| s.kit_open_search(0, w, cx)));
            let account = kit.kept.account.clone().unwrap_or_default();
            column = column.when(!account.is_empty(), |d| d.child(ds::caption(account))).child(div().child(search));
        }
        if kit.linked() || !kit.kept.items.is_empty() {
            column = column.child(self.pieces(Kind::Camera, cx)).child(self.pieces(Kind::Lens, cx));
        }
        let column = column.children((!kit.note.is_empty()).then(|| ds::note(kit.note.clone(), true)));
        let column = ds::scroller::scrolled_on("kit-column", column).w(px(theme::PANEL_WIDTH)).flex_none().h_full();
        column.bg(c(theme::PANEL)).border_l_1().border_color(c(theme::SEPARATOR)).into_any_element()
    }

    /// One kind's pieces, the Kit's then the sheet's picks, or the words saying there are none.
    fn pieces(&self, kind: Kind, cx: &Context<Self>) -> AnyElement {
        let (title, empty) = if kind == Kind::Camera { (tr("Bodies"), tr("No body yet")) } else { (tr("Lenses"), tr("No lens yet")) };
        let default = self.kit.default_of(kind);
        let kept: Vec<&Piece> = self.kit.kept.of(kind).collect();
        let cards = kept.iter().enumerate().map(|(i, p)| self.card(kind, i, p, default.as_deref() == Some(p.name.as_str()), cx));
        let block = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::heading(title));
        let block = if kept.is_empty() { block.child(ds::caption(empty)) } else { block.children(cards) };
        block.into_any_element()
    }

    /// A piece of the Kit: its name, its facts and the photos naming it, its default and removal under its name.
    fn card(&self, kind: Kind, at: usize, p: &Piece, preferred: bool, cx: &Context<Self>) -> AnyElement {
        let named = self.kit.counts.as_ref().map(|counts| if kind == Kind::Camera { counts.body(&p.name) } else { counts.lens(&p.name) });
        let facts = match named {
            Some(n) => format!("{} · {}", words::detail(p), oni_i18n::trn("{n} photo", "{n} photos", n as u64)),
            None => words::detail(p),
        };
        let id = |what: &str| format!("kit-{}-{what}-{at}", if kind == Kind::Camera { "body" } else { "lens" });
        let default = if preferred { tr("Remove Default") } else { tr("Set as Default") };
        let default = ds::key_as(id("default"), default, Tone::Bare, Height::Small).on_click(cx.listener(move |s, _e, _w, cx| s.kit_prefer(kind, at, cx)));
        let remove = ds::key_as(id("remove"), tr("Remove from My Kit"), Tone::Bare, Height::Small).on_click(cx.listener(move |s, _e, w, cx| s.kit_remove(kind, at, w, cx)));
        let url = p.url.clone();
        let more = ds::key_as(id("more"), tr("More for {}").replace("{}", &p.name), Tone::Bare, Height::Small)
            .on_click(cx.listener(move |s, _e, _w, _cx| s.kit_page(|service| service.page(&url))));
        let name = div().flex().items_center().gap(px(theme::SPACE_XS)).child(p.name.clone()).when(preferred, |d| d.child(ds::caption(tr("Default"))));
        let keys = div().flex().flex_wrap().gap(px(theme::SPACE_XS)).child(default).child(remove).child(more);
        div().flex().flex_col().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_SM)).rounded(theme::radius_card()).bg(c(theme::KEYCAP))
            .child(name)
            .child(ds::caption(facts))
            .child(keys)
            .into_any_element()
    }
}

impl Studio {
    /// Settings' The Lens DB: its credited mark, who is connected, and the key that changes it; Connect closes Settings
    /// first, as the sign-in goes on in the browser and the Kit's column.
    pub fn lens_db(&self, cx: &Context<Self>) -> AnyElement {
        let kit = &self.kit;
        let (said, key) = if kit.waiting() {
            (tr("Waiting for your browser to finish signing in.").to_string(), None)
        } else if kit.linked() {
            let account = kit.kept.account.clone().unwrap_or_default();
            let said = tr("Connected as {}: your Kit fills the camera and the lens of your exports.").replace("{}", &account);
            let disconnect = ds::key("tldb-disconnect", tr("Disconnect")).told(tr("Signs ONI out of The Lens DB; your Kit stays there"));
            (said, Some(disconnect.on_click(cx.listener(|s, _e, _w, cx| s.kit_disconnect(cx)))))
        } else {
            let connect = ds::key("tldb-connect", tr("Connect The Lens DB")).on_click(cx.listener(|s, _e, _w, cx| {
                s.settings_sheet.open = false;
                s.kit_connect(false, cx);
            }));
            (tr("Not connected: your Kit shows where nothing is picked in the archive.").to_string(), Some(connect))
        };
        let column = div().flex().flex_col().items_start().gap(px(theme::SPACE_SM)).child(tldb_mark(cx));
        column.child(ds::note(said, false)).children(key).into_any_element()
    }
}

/// The Lens DB's mark as the contract credits it: the mention, its aperture in the text's ink cut by the panel's, and its
/// name in capitals, as tall as a note's line; a press opens its site.
fn tldb_mark(cx: &Context<Studio>) -> impl IntoElement {
    let size = theme::NOTE_LINE;
    let aperture = gpui::img(gpui::ImageSource::Image(aperture(theme::TEXT))).size(px(size)).flex_none();
    let name = div().text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::BOLD).text_color(c(theme::TEXT)).child(tr("THE LENS DB"));
    let mark = div().id("tldb-mark").flex().items_center().gap(px((size / 3.0).round())).cursor_pointer();
    let mark = mark.child(ds::caption(tr("Catalogue provided by"))).child(aperture).child(name);
    mark.on_click(cx.listener(|s, _e, _w, _cx| s.kit_page(|service| service.page(&service.site))))
}

/// The aperture in the theme's inks as the appearance lays them, the disc in `ink` and the blades in the panel's,
/// drawn once for each ink and appearance.
fn aperture(ink: theme::Colour) -> Arc<gpui::Image> {
    let code = |token: theme::Colour| {
        let v = gpui::Rgba::from(c(token));
        let byte = |x: f32| (x * 255.0).round() as u8;
        (format!("#{:02x}{:02x}{:02x}", byte(v.r), byte(v.g), byte(v.b)), v.a)
    };
    let ((ink, alpha), (ground, _)) = (code(ink), code(theme::PANEL));
    let key = format!("{ink}{alpha}{ground}");
    thread_local! {
        static MARKS: RefCell<Vec<(String, Arc<gpui::Image>)>> = const { RefCell::new(Vec::new()) };
    }
    MARKS.with_borrow_mut(|marks| match marks.iter().find(|(laid, _)| *laid == key) {
        Some((_, image)) => image.clone(),
        None => {
            let svg = include_str!("../../resources/tldb-mark.svg").replace("{ink-opacity}", &format!("{alpha:.3}"));
            let svg = svg.replace("{ink}", &ink).replace("{ground}", &ground);
            let image = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, svg.into_bytes()));
            marks.push((key, image.clone()));
            image
        }
    })
}

/// The disc beside a name The Lens DB gives: the aperture in the secondary ink.
pub fn tldb_disc() -> Arc<gpui::Image> {
    aperture(theme::TEXT_SECONDARY)
}

impl Studio {
    /// A script's step on the Kit: `connect`, `sign-up`, `approve` (the simulated service answering the page kept in the
    /// browser's place), `cancel`, `disconnect`, `search <0-2>`, `type <words>`, `take <i>`, `done`, `prefer <body|lens> <i>`,
    /// `drop <known field>`.
    pub fn kit_step(&mut self, verb: &str, arg: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let at = || arg.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let kind = if arg.starts_with("lens") { Kind::Lens } else { Kind::Camera };
        match verb {
            "connect" | "sign-up" => self.kit_connect(verb == "sign-up", cx),
            "approve" => {
                let page = self.kit.browsed.take().zip(oni_engine::kit::TldbSite::simulated_service());
                if let Some((url, fake)) = page {
                    follow(fake.approve(&url, false));
                }
            }
            "cancel" => self.kit_cancel(cx),
            "disconnect" => self.kit_disconnect(cx),
            "search" => self.kit_open_search(at(), window, cx),
            "type" => {
                if let Some(field) = self.kit.field.clone() {
                    field.update(cx, |f, cx| f.typed(arg, cx));
                }
            }
            "take" => self.kit_take(at(), cx),
            "done" => self.kit_done(cx),
            "prefer" => self.kit_prefer(kind, at(), cx),
            "drop" => crate::kit::known::KnownAt::named(arg).into_iter().for_each(|at| self.known_drop(at, window, cx)),
            _ => {}
        }
    }
}

/// The address the simulated service sent the browser to, asked on a thread of its own as a browser would.
fn follow(address: String) {
    let Some(rest) = address.strip_prefix("http://") else { return };
    let (host, path) = rest.split_once('/').map_or((rest.to_string(), "/".to_string()), |(h, p)| (h.to_string(), format!("/{p}")));
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        if let Ok(mut s) = std::net::TcpStream::connect(&host) {
            let _ = write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
            let _ = s.read_to_end(&mut Vec::new());
        }
    });
}

/// The Lens DB offered: what it brings, then Connect and Create an Account.
fn pitch(cx: &Context<Studio>) -> AnyElement {
    let points = [oni_i18n::marked("Fill your photos' EXIF with ease"), oni_i18n::marked("Track your camera collection"), oni_i18n::marked("Free: two independent projects, no ads"), oni_i18n::marked("Your photos never leave your computer")];
    let points = points.map(|p| div().text_size(px(theme::LABEL_SIZE)).child(format!("· {}", tr(p))));
    let connect = ds::key_as("kit-connect", tr("Connect The Lens DB"), Tone::Accent, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(false, cx)));
    let account = ds::key_as("kit-sign-up", tr("Create an Account"), Tone::Bare, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(true, cx)));
    let keys = div().flex().flex_wrap().gap(px(theme::SPACE_SM)).child(connect).child(account);
    div()
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_SM))
        .child(ds::heading(tr("Import your Kit from The Lens DB")))
        .children(points)
        .child(ds::caption(tr("ONI partners with The Lens DB, an open, community-edited database of more than 12,000 cameras and lenses.")))
        .child(keys)
        .child(ds::caption(tr("Disconnect at any time in Settings")))
        .into_any_element()
}
