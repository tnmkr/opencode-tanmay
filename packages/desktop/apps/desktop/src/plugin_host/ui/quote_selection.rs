//! The floating Quote button over a selection inside a plugin's `ui.markdown` (`onQuote`).
//!
//! A markdown node with an `onQuote` handler watches its selection and keeps the handler beside
//! the selected text in a registered kernel slot. A `FLOATING_CHROME` overlay draws the same
//! Quote button the timeline uses; pressing it runs the plugin handler with `event.text` holding
//! the selection. This is separate from the main composer's quote state and toolbar.

use std::cell::Cell;

use rune::{Anim, Cx, El, SelectionChange, Spring, TextStyle, Transition, Tx, icon, row, text};
use rune_psychoscript::{Data, Press};
use session_view::composer::composer_fill;
use session_view::palette::Elevate as _;

use crate::App;
use crate::palette::Pal;

#[derive(Clone)]
struct Offer {
    owner: String,
    text: String,
    press: Press,
}

pub struct Selection {
    offer: Option<Offer>,
    anchor: Cell<Option<[f32; 4]>>,
}

impl Default for Selection {
    fn default() -> Self {
        Self { offer: None, anchor: Cell::new(None) }
    }
}

/// Registered by `PluginHostFeature`; zero fields on `struct App`.
pub(crate) static QUOTE_SELECTION: opencode_kernel::Slot<Selection> = opencode_kernel::Slot::new();

/// A selection change in a plugin Markdown node with an `onQuote` handler.
pub fn changed(app: &mut App, owner: &str, press: &Press, change: &SelectionChange, tx: &mut Tx) {
    let next = if change.dragging() {
        None
    } else {
        change.selection().and_then(|sel| {
            let text = sel.text();
            let trimmed = text.trim();
            if trimmed.is_empty() || sel.truncated() || text.len() > crate::quote::MAX_LEN {
                return None;
            }
            Some(Offer { owner: owner.to_owned(), text: trimmed.to_owned(), press: press.clone() })
        })
    };
    let slot = app.kernel.slots.get_mut(&QUOTE_SELECTION);
    if next.is_none() && slot.offer.as_ref().is_some_and(|offer| offer.owner != owner) {
        return;
    }
    let changed = match (&slot.offer, &next) {
        (None, None) => false,
        (Some(a), Some(b)) => a.text != b.text,
        _ => true,
    };
    slot.offer = next;
    if changed {
        tx.instant();
    }
}

pub fn offered(app: &App) -> bool {
    app.kernel.slots.get(&QUOTE_SELECTION).offer.is_some()
}

pub fn dismiss(app: &mut App) {
    app.kernel.slots.get_mut(&QUOTE_SELECTION).offer = None;
}

fn activate(app: &mut App, tx: &mut Tx) {
    let offer = app.kernel.slots.get_mut(&QUOTE_SELECTION).offer.take();
    let Some(offer) = offer else { return };
    tx.instant();
    tx.clear_text_selection();
    offer.press.run(app, tx, vec![("text", Data::String(offer.text))]);
    crate::plugin_host::requests::carry_out(app, tx);
}

const GAP: f32 = 8.0;
const BUTTON: TextStyle = TextStyle::new(13.0, 530.0).lh(20.0).tracking(-0.04);

fn button_shell(p: &Pal) -> El {
    row()
        .key("plugin-quote-add")
        .role("button")
        .label_static(opencode_i18n::t!("session.quote.add"))
        .help(opencode_i18n::t!("session.quote.add"))
        .h(24.0)
        .px(9.0)
        .gap(6.0)
        .center_y()
        .radius(4.0)
        .child(icon(&crate::quote::OUTLINE_QUOTE, 16.0).color(p.text))
        .child(text(opencode_i18n::t!("session.quote.add")).font(BUTTON).color(p.text))
}

fn toolbar_shell(p: &Pal, button: El) -> El {
    row()
        .key("plugin-quote-toolbar")
        .role("toolbar")
        .label_static(opencode_i18n::t!("session.quote.actions"))
        .padding(2.0)
        .gap(2.0)
        .center_y()
        .radius(8.0)
        .fill(composer_fill(p))
        .elevate(p.raised)
        .transition(Transition::none())
        .motion(Spring::NONE)
        .opacity_motion(Anim::INSTANT)
        .keeps_text_selection()
        .child(button)
}

/// The `FLOATING_CHROME` overlay: the floating Quote button over the plugin Markdown selection,
/// plus the invisible anchor the plugin's floating comment popover opens beside.
pub fn overlay(s: &App, p: &Pal, cx: &mut Cx<App>) -> Vec<El> {
    let slot = s.kernel.slots.get(&QUOTE_SELECTION);
    let has_offer = slot.offer.is_some();
    let mut placement: Option<(f32, f32, f32, f32, [f32; 4], Vec<[f32; 4]>)> = None;
    if has_offer {
        let rects = cx.selection_rects();
        if !rects.is_empty() {
            let origin = cx.layout_with("zoomed", |r| [r[0], r[1]]).unwrap_or([0.0, 0.0]);
            let view = cx
                .layout_with("zoomed", move |r| [r[0] - origin[0], r[1] - origin[1], r[2], r[3]])
                .unwrap_or([0.0, 0.0, 1280.0, 800.0]);
            let rel: Vec<[f32; 4]> = rects.into_iter().map(|r| [r[0] - origin[0], r[1] - origin[1], r[2], r[3]]).collect();
            let first = rel[0];
            let last = rel[rel.len() - 1];
            let top = rel.iter().map(|r| r[1]).fold(first[1], f32::min);
            let bottom = rel.iter().map(|r| r[1] + r[3]).fold(last[1] + last[3], f32::max);
            let left = rel.iter().map(|r| r[0]).fold(first[0], f32::min);
            let right = rel.iter().map(|r| r[0] + r[2]).fold(first[0] + first[2], f32::max);
            let anchor = [left, top, (right - left).max(1.0), (bottom - top).max(1.0)];
            slot.anchor.set(Some(anchor));
            placement = Some((left, right, top, bottom, view, rel));
        }
    }
    let mut out = Vec::new();
    if let Some([x, y, w, h]) = slot.anchor.get() {
        out.push(
            rune::el()
                .key("plugin-quote-anchor")
                .absolute(x, y)
                .w(w)
                .h(h)
                .opacity(0.0)
                .focusable(false)
                .inert(),
        );
    }
    if !has_offer {
        return out;
    }
    let Some((left, right, top, bottom, view, rects)) = placement else { return out };
    let size = cx.layout_size("plugin-quote-toolbar").map(|[w, h]| (w, h));
    let opacity = if size.is_some() { 1.0 } else { 0.0 };
    let (w, h) = size.unwrap_or((88.0, 28.0));
    let (vx, vy, vw, vh) = (view[0], view[1], view[2], view[3]);
    let above = top - h - GAP;
    let below = bottom + GAP;
    let y = if above >= vy + GAP {
        above
    } else if below + h <= vy + vh - GAP {
        below
    } else {
        (vy + vh - h - GAP).max(vy + GAP)
    };
    let x = ((left + right - w) / 2.0).max(vx + GAP).min((vx + GAP).max(vx + vw - w - GAP));
    let _ = rects;
    let button = button_shell(p)
        .hover(p.hover)
        .press(p.pressed)
        .on_press(move |app: &mut App, tx: &mut Tx| activate(app, tx));
    out.push(
        toolbar_shell(p, button)
            .absolute(x, y)
            .unmirrored()
            .paint_contained_self()
            .opacity(opacity),
    );
    out
}
