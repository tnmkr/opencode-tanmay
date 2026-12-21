//! Host quote overlays for plugin panel quote targets (for example `/btw` sidechat tabs).
//!
//! The main composer's quote editor and toolbar live in `features/annotations`; these call the
//! same shared views for each visible panel target, so a sidechat selection gets the exact same
//! floating toolbar, comment editor, placement, mentions and cards.

use rune::{Cx, El, Tx};

use crate::App;
use crate::palette::Pal;
use crate::quote::{QuoteHost as _, QuoteTarget};

fn targets(app: &App) -> Vec<QuoteTarget> {
    crate::quote::panel_targets(app)
        .into_iter()
        .map(QuoteTarget::Panel)
        .filter(|target| app.quote_session_for(target).is_some())
        .collect()
}

pub fn toolbar_overlay(s: &App, p: &Pal, cx: &mut Cx<App>) -> Vec<El> {
    let mut out = Vec::new();
    for target in targets(s) {
        if let Some(el) = crate::quote::toolbar_for(s, &target, p, cx) {
            out.push(el);
        }
    }
    out
}

pub fn editor_overlay(s: &App, p: &Pal, cx: &mut Cx<App>) -> Vec<El> {
    let mut out = Vec::new();
    for target in targets(s) {
        out.extend(crate::quote::editor::view_for(s, &target, p, cx));
    }
    out
}

pub fn offered(app: &App) -> bool {
    targets(app).iter().any(|target| app.quotes_for(target).offered())
}

pub fn dismiss(app: &mut App, tx: &mut Tx) -> bool {
    let targets = targets(app);
    let mut any = false;
    for target in targets {
        any |= crate::quote::dismiss_for(app, &target, tx);
    }
    any
}
