//! The Settings sheet the header's gear opens, each switch the same preference as its menu item so
//! the two never disagree, and the key clicks that one of them silences.

use super::*;
use crate::AppSettings;
use std::sync::atomic::Ordering;

/// The projects the About page credits, in its keys' order.
/// The credited works' pages, in the order About names them.
pub const CREDITS: [&str; 4] = ["https://github.com/andreavolpato/spektrafilm", "https://github.com/hanatos/vkdt", "https://github.com/Visillect/CubePlusPlus", "https://github.com/HarpeLm/Heifer"];

impl Ctl {
    /// Settings' automatic modes made the ones every rest lays, the panel's rests and resets shown on them.
    pub(super) fn rest_on_auto_modes(self: &Rc<Self>) {
        self.state.borrow().preferences.auto_modes().make_current();
        self.publish_settings();
        self.publish(false);
    }

    pub(super) fn wire_settings(me: &Rc<Self>, window: &MainWindow) {
        let p = me.clone();
        window.global::<AppSettings>().on_flip(move |action| p.act(action));
        let p = me.clone();
        window.global::<AppSettings>().on_language_picked(move |i| p.pick_language(i));
        let p = me.clone();
        window.global::<AppSettings>().on_appearance_picked(move |i| p.pick_appearance(i));
        let p = me.clone();
        window.global::<AppSettings>().on_auto_balance_picked(move |i| {
            let auto = usize::try_from(i - 1).ok().and_then(|i| oni_core::balance::Auto::ALL.get(i));
            let name = auto.and_then(|a| serde_json::to_value(a).ok()).unwrap_or_else(|| crate::preferences::BALANCE_OFF.into());
            p.remember(crate::preferences::AUTO_BALANCE, name);
            p.rest_on_auto_modes();
        });
        let p = me.clone();
        window.global::<AppSettings>().on_close(move || p.act(crate::Act::CloseSettings));
        window.global::<AppSettings>().on_open_credit(|i| {
            if let Some(url) = CREDITS.get(i as usize) {
                crate::system::open_url(url);
            }
        });
        let p = me.clone();
        window.global::<crate::Clicks>().on_press(move || {
            if !p.state.borrow().muted {
                crate::sound::press();
            }
        });
        let p = me.clone();
        window.global::<crate::Clicks>().on_release(move || {
            if !p.state.borrow().muted {
                crate::sound::release();
            }
        });
    }

    pub(super) fn open_settings(&self) {
        self.show_phones();
        if let Some(w) = self.window() {
            w.global::<AppSettings>().set_shown(true);
        }
    }

    pub(super) fn close_settings(&self) {
        if let Some(w) = self.window() {
            w.global::<AppSettings>().set_shown(false);
        }
    }

    /// The Settings' language: 0 the system's, then English, French, Spanish; every text set from
    /// here is written again in it, the interface's own changing by itself.
    fn pick_language(self: &Rc<Self>, index: i32) {
        let language = usize::try_from(index - 1).ok().and_then(|i| oni_i18n::Language::ALL.get(i).copied());
        self.remember(preferences::LANGUAGE, language.map_or(serde_json::Value::Null, |l| l.key().into()));
        crate::language::speak(language);
        self.relocalised();
    }

    /// The Settings' appearance, laid on every window at once.
    fn pick_appearance(&self, index: i32) {
        let Some(appearance) = usize::try_from(index).ok().and_then(|i| crate::appearance::Appearance::ALL.get(i).copied()) else { return };
        self.remember(preferences::APPEARANCE, appearance.key().into());
        crate::appearance::choose(appearance);
        self.publish_settings();
    }

    /// Every text the Rust side lays in the window, written again in the language now spoken.
    fn relocalised(self: &Rc<Self>) {
        self.publish_menus();
        self.publish_bar();
        self.publish_settings();
        self.publish_status();
        self.publish_tree();
        self.publish_navigator();
        self.publish_info();
        self.publish_framing();
        self.publish_dedust();
        self.publish_roll_tab();
        self.publish_presets();
        self.publish_export();
        self.publish_mode();
        self.publish_organising();
        self.publish_projects();
        self.publish_prepare();
    }

    pub(super) fn publish_settings(&self) {
        let Some(w) = self.window() else { return };
        let s = w.global::<AppSettings>();
        let chosen = crate::language::chosen(&self.state.borrow().preferences);
        s.set_language(chosen.and_then(|l| oni_i18n::Language::ALL.iter().position(|a| *a == l)).map_or(0, |i| i as i32 + 1));
        let appearance = crate::appearance::chosen();
        s.set_appearance(crate::appearance::Appearance::ALL.iter().position(|a| *a == appearance).unwrap_or(1) as i32);
        s.set_clicks(!self.state.borrow().muted);
        s.set_keep_zoom(crate::viewport::KEEP_ZOOM.load(Ordering::Relaxed));
        s.set_full_decode(crate::render::FULL_DECODE.load(Ordering::Relaxed));
        s.set_whole_roll_after_prepare(self.state.borrow().preferences.whole_roll_after_prepare());
        let modes = self.state.borrow().preferences.auto_modes();
        s.set_auto_white_point(modes.white);
        let chosen = modes.balance.and_then(|a| oni_core::balance::Auto::ALL.iter().position(|b| *b == a));
        s.set_auto_balance(chosen.map_or(0, |i| i as i32 + 1));
        s.set_filtration_cmy(self.state.borrow().preferences.filtration_cmy());
        s.set_share_invite(self.state.borrow().preferences.export_invite());
        s.set_screen_gamut(self.state.borrow().screen_gamut);
        s.set_version(oni_i18n::tr!("Version {version}", version = crate::updates::version()).into());
        let pairing = w.global::<crate::Pairing>();
        s.set_phones(pairing.get_phones());
        s.set_can_forget(pairing.get_can_forget());
    }
}
