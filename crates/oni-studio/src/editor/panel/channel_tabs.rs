//! A block holding the three channels' sliders shows one channel at a time under R, G and B, a dot
//! on the tab of a channel moved from its rest.

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, div, prelude::*};
use crate::ds::theme::px;
use oni_core::knob::{Channel, Knob};
use oni_i18n::tr;
use oni_params::Param;

/// The channel a slider belongs to, if it is one channel's own.
fn channel_of(p: &Param) -> Option<Channel> {
    match p.slider()?.knob {
        Knob::ChannelWhite(ch) | Knob::ChannelBlack(ch) | Knob::ChannelMid(ch) | Knob::ChannelContrast(ch) => Some(ch),
        _ => None,
    }
}

impl Studio {
    /// The tabs over a block of the channels' sliders and the sliders of the channel picked; any other block whole.
    pub fn channel_split(&self, shown: &[&'static Param], cx: &Context<Self>) -> (Option<AnyElement>, Vec<&'static Param>) {
        if !shown.iter().any(|p| channel_of(p).is_some()) {
            return (None, shown.to_vec());
        }
        let photos = self.store.lives();
        let moved = |ch: Channel| shown.iter().filter(|p| channel_of(p) == Some(ch)).any(|p| p.moved_over(&photos, oni_core::auto::Modes::current()));
        let tabs = [oni_i18n::marked("R"), oni_i18n::marked("G"), oni_i18n::marked("B")].into_iter().enumerate().map(|(i, letter)| {
            let dot = div().absolute().top(px(theme::SPACE_XS)).right(px(theme::SPACE_SM)).size(px(theme::SPACE_XS)).rounded_full().bg(c(theme::ACCENT));
            let tab = ds::segment(format!("channel-{letter}"), tr(letter), i == self.editor.panel.channel_tab).flex_1().when(moved(Channel::ALL[i]), |d| d.child(dot));
            tab.on_click(cx.listener(move |this, _e, _w, cx| {
                this.editor.panel.channel_tab = i;
                cx.notify();
            }))
        });
        let picked = Channel::ALL[self.editor.panel.channel_tab.min(2)];
        let laid = shown.iter().copied().filter(|p| channel_of(p).is_none_or(|ch| ch == picked)).collect();
        let pick = |this: &mut Studio, i: usize, _w: &mut gpui::Window, cx: &mut Context<Studio>| {
            this.editor.panel.channel_tab = i;
            cx.notify();
        };
        let tabs = self.keyed(ds::segmented().children(tabs), "channel-tabs", vec![true; 3], Some(self.editor.panel.channel_tab.min(2)), pick, cx);
        (Some(tabs.into_any_element()), laid)
    }
}
