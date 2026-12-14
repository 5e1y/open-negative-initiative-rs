//! Updates: on a build the release stamped, the feed read on a schedule off this thread; the bar's key
//! while an update waits; a check asked for answered on a sheet; a verified archive laid in place as the studio quits.

use crate::app::asking::Ask;
use crate::ds;
use crate::studio::Studio;
use gpui::{Context, Div, Stateful, StatefulInteractiveElement, Task, Window};
use oni_engine::preferences::Preferences;
use oni_engine::updates::{self as feed, Item};
use oni_engine::{system, timing, web};
use oni_i18n::tr;
use oni_settings::Date;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Default)]
pub struct Updates {
    pub available: Option<Item>,
    pub checking: bool,
    pub downloading: bool,
    /// The next scheduled check, dropped when another replaces it.
    timer: Option<Task<()>>,
}

impl Studio {
    /// At launch: this version's first launch told to the site, then a check once the interval since the last has passed.
    pub fn start_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !feed::stamped() {
            return;
        }
        self.report_install();
        let last = Preferences::load(&self.support).string(feed::LAST_CHECK_KEY).and_then(Date::parse_iso8601);
        let since = last.map_or(f64::INFINITY, |d| (Date::now().unix_seconds() - d.unix_seconds()).max(0.0));
        self.schedule_check(Duration::from_secs_f64((feed::CHECK_INTERVAL.as_secs_f64() - since).max(0.0)), window, cx);
    }

    fn schedule_check(&mut self, delay: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.updates.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |this, window, cx| this.check_for_updates(false, window, cx));
        }));
    }

    fn report_install(&self) {
        let support = self.support.clone();
        let version = feed::version().to_string();
        let prefs = Preferences::load(&support);
        let ours = prefs.string(feed::LAST_LAUNCHED_KEY).map(str::to_string);
        if ours.as_deref() == Some(version.as_str()) {
            return;
        }
        let checked = prefs.string(feed::LAST_CHECK_KEY).is_some();
        std::thread::spawn(move || {
            let told = match feed::prior::from(&version, ours, checked) {
                Some(from) => web::bytes(&feed::installed_url(&version, from.as_deref(), feed::os())).is_ok(),
                None => true,
            };
            if told {
                let _ = Preferences::load(&support).set(feed::LAST_LAUNCHED_KEY, version.into());
            }
        });
    }

    /// The feed read off this thread; `asked`, the answer shown whatever it is.
    pub fn check_for_updates(&mut self, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.updates.checking {
            return;
        }
        self.updates.checking = true;
        let _ = Preferences::load(&self.support).set(feed::LAST_CHECK_KEY, Date::now().iso8601().into());
        let (build, system) = (feed::build().to_string(), feed::system());
        let found = cx.background_executor().spawn(async move {
            let items = web::bytes(feed::feed()).and_then(|bytes| feed::parse(&String::from_utf8_lossy(&bytes)))?;
            Ok::<_, String>(feed::newest(&items, &build, system.as_deref()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let _ = this.update_in(cx, |this, window, cx| this.update_checked(found, asked, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn update_checked(&mut self, found: Result<Option<Item>, String>, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.updates.checking = false;
        if let Ok(item) = &found {
            self.updates.available = item.clone();
        }
        if feed::stamped() {
            self.schedule_check(feed::CHECK_INTERVAL, window, cx);
        }
        cx.notify();
        if !asked {
            return;
        }
        let offered = matches!(found, Ok(Some(_)));
        let asked = match &found {
            Ok(Some(item)) => {
                let (title, message) = feed::found(item);
                Ask::confirm(title, message, tr("Download"), ds::ask::Role::Confirm)
            }
            Ok(None) => {
                let (title, message) = feed::up_to_date();
                Ask::advice(title, message)
            }
            Err(_) => Ask::advice(tr(feed::ERROR_TITLE), tr(feed::CHECK_FAILED)),
        };
        self.ask(asked, move |this, at, cx| if offered && at == Some(0) { this.download_update(cx) }, cx);
    }

    /// The archive downloaded and checked against the EdDSA key off this thread, then laid in place.
    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let Some(enclosure) = self.updates.available.as_ref().and_then(|i| i.enclosure.clone()) else { return };
        if self.updates.downloading {
            return;
        }
        self.updates.downloading = true;
        let folder = system::downloads();
        let kept = cx.background_executor().spawn(async move {
            let failed = || tr(feed::DOWNLOAD_FAILED).to_string();
            let bytes = web::bytes(&enclosure.url).map_err(|_| failed())?;
            feed::checked(&enclosure, &bytes, feed::PUBLIC_KEY).map_err(|e| tr(e).to_string())?;
            std::fs::create_dir_all(&folder).map_err(|_| failed())?;
            let path = free_name(&folder, &feed::file_name(&enclosure.url));
            std::fs::write(&path, &bytes).map_err(|_| failed())?;
            Ok::<PathBuf, String>(path)
        });
        cx.spawn(async move |this, cx| {
            let kept = kept.await;
            let _ = this.update(cx, |this, cx| this.update_downloaded(kept, cx));
        })
        .detach();
        cx.notify();
    }

    fn update_downloaded(&mut self, kept: Result<PathBuf, String>, cx: &mut Context<Self>) {
        self.updates.downloading = false;
        match kept {
            Ok(path) => match oni_engine::update_install::prepare(&path) {
                // The update installs once the app ends, which waits for the writes and asks where it would lose work.
                Ok(()) if self.may_close(cx) => return cx.quit(),
                Ok(()) => {}
                Err(why) => {
                    timing::line(&format!("update left to install by hand: {why}"));
                    system::reveal(&path);
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.say_in_status(oni_i18n::tr!("{name} is in Downloads, its signature checked: open it to install.", name = name), cx);
                }
            },
            Err(message) => self.ask(Ask::advice(tr(feed::ERROR_TITLE), message), |_, _, _| {}, cx),
        }
        cx.notify();
    }

    /// The bar's key while an update waits, busy while it downloads.
    pub fn update_key(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let item = self.updates.available.as_ref()?;
        // EXPORT's slot while an update waits, out of reach while it downloads or a sheet covers the bar; the export
        // keeps its chord.
        let (label, free) = if self.updates.downloading { (tr("UPDATING").to_string(), false) } else { (feed::key_title(), !self.covered()) };
        let chord = format!("{}E", oni_engine::platform::keys(oni_engine::platform::Platform::THIS).command);
        let help = oni_i18n::tr!("Download version {version} · export stays on {key}", version = item.display, key = chord);
        let key = ds::Told::told(ds::cap("update", Some("download"), &label, crate::ds::theme::ACCENT, free), help);
        Some(if free { key.on_click(cx.listener(|this, _e, _w, cx| this.download_update(cx))) } else { key })
    }
}

/// A name in `folder` no file holds yet, numbered as the Finder numbers a copy.
fn free_name(folder: &Path, name: &str) -> PathBuf {
    (1..).map(|n| folder.join(oni_library::paths::numbered(name, n))).find(|p| !p.exists()).unwrap_or_else(|| folder.join(name))
}
