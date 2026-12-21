//! The floating Quote button over a selection inside a plugin's `ui.markdown` (`onQuote`).
//!
//! A markdown node with an `onQuote` handler watches its selection and keeps the handler beside
//! the selected text in a registered kernel slot. A `FLOATING_CHROME` overlay draws the same
//! Quote button the timeline uses; pressing it runs the plugin handler with `event.text` holding
//! the selection. This is separate from the main composer's quote state and toolbar.

use rune::{Cx, El, SelectionChange, Tx};
use rune_psychoscript::{Data, Press};

use crate::App;
use crate::palette::Pal;

#[derive(Clone)]
struct Offer {
    owner: String,
    text: String,
    press: Press,
}

#[derive(Default)]
pub struct Selection {
    offer: Option<Offer>,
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

/// The `FLOATING_CHROME` overlay: the floating Quote button over the plugin Markdown selection.
pub fn overlay(s: &App, p: &Pal, cx: &mut Cx<App>) -> Vec<El> {
    if s.kernel.slots.get(&QUOTE_SELECTION).offer.is_none() {
        return Vec::new();
    }
    let rects = cx.selection_rects();
    let Some(&first) = rects.first() else { return Vec::new() };
    let origin = cx.layout_with("zoomed", |r| [r[0], r[1]]).unwrap_or([0.0, 0.0]);
    let view = cx
        .layout_with("zoomed", move |r| [r[0] - origin[0], r[1] - origin[1], r[2], r[3]])
        .unwrap_or([0.0, 0.0, 1280.0, 800.0]);
    let rects: Vec<[f32; 4]> = rects.into_iter().map(|r| [r[0] - origin[0], r[1] - origin[1], r[2], r[3]]).collect();
    let first = [first[0] - origin[0], first[1] - origin[1], first[2], first[3]];
    let last = rects[rects.len() - 1];
    let top = rects.iter().map(|r| r[1]).fold(first[1], f32::min);
    let bottom = rects.iter().map(|r| r[1] + r[3]).fold(last[1] + last[3], f32::max);
    let left = rects.iter().map(|r| r[0]).fold(first[0], f32::min);
    let right = rects.iter().map(|r| r[0] + r[2]).fold(first[0] + first[2], f32::max);
    let size = cx.layout_size("quote-toolbar").map(|[w, h]| (w, h));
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
    vec![
        crate::quote::bar_with::<App>(p, false, move |app, tx| activate(app, tx))
            .absolute(x, y)
            .unmirrored()
            .paint_contained_self()
            .opacity(opacity),
    ]
}
