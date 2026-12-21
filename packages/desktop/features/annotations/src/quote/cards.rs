//! Comments as cards (Desktop's `CommentCard`): in the composer, where a click opens a quote's
//! comment editor (`quote-comment.tsx`) or reveals a file comment in the view it was written in
//! (`toggleContext`, `openComment`), and in the user bubble that sent them.

use std::hash::{DefaultHasher, Hash, Hasher};

use rune::{El, Tx, el};
use session_view::composer::attachments::remove_button;
use session_view::palette::Pal;

pub use session_view::user_parts::comment_card as card;

use super::{Pending, QuoteHost, QuoteTarget};

/// The composer's comment cards, before its files (`editor.tsx`), each with a round remove
/// button on hover.
pub fn chips<H: QuoteHost + 'static>(s: &H, p: &Pal) -> Vec<El> {
    chips_for(s, &QuoteTarget::Composer, p)
}

pub fn chips_for<H: QuoteHost + 'static>(s: &H, target: &QuoteTarget, p: &Pal) -> Vec<El> {
    s.quotes_for(target).items.iter().map(|item| chip::<H>(s, target, p, item)).collect()
}

fn chip<H: QuoteHost + 'static>(s: &H, target: &QuoteTarget, p: &Pal, item: &Pending) -> El {
    let key = item.key;
    let card_key = chip_key_for(target, key);
    if item.comment.file().is_some() {
        let active = s.active_line_comment_card() == Some(key);
        let body = card(p, &item.comment, false, active, false)
            .role("button")
            .on_press(move |s: &mut H, tx: &mut Tx| on_file_card_press(s, key, tx));
        let remove = remove_button(p, "", 160.0, move |s: &mut H| on_file_card_remove(s, key));
        return el().key(card_key).hover_group().child(body).child(remove);
    }
    if let Some(note) = item.comment.note() {
        let origin = note.origin.clone();
        let href = note.live_href.clone().or_else(|| note.href.clone()).unwrap_or_default();
        let mut body = card(p, &item.comment, false, false, false).role("button");
        if !href.is_empty() {
            body = body.on_press(move |s: &mut H, tx: &mut Tx| s.open_note_card(&origin, &href, tx));
        }
        let t_remove = target.clone();
        let remove = remove_button(p, "", 160.0, move |s: &mut H| on_quote_card_remove(s, &t_remove, key));
        return el().key(card_key).hover_group().child(body).child(remove);
    }
    let active = s.quotes_for(target).comment.key() == Some(key);
    let t_press = target.clone();
    let t_remove = target.clone();
    let body = card(p, &item.comment, true, active, false)
        .role("button")
        .label_static(opencode_i18n::t!("session.quote.add"))
        .on_press(move |s: &mut H, tx: &mut Tx| on_quote_card_press(s, &t_press, key, tx));
    let remove = remove_button(p, "", 160.0, move |s: &mut H| on_quote_card_remove(s, &t_remove, key));
    el().key(card_key).hover_group().child(body).child(remove)
}

fn on_file_card_press(host: &mut dyn QuoteHost, key: u64, tx: &mut Tx) {
    host.open_line_comment_card(key, tx);
}

fn on_file_card_remove(host: &mut dyn QuoteHost, key: u64) {
    host.remove_line_comment_card(key);
}

fn on_quote_card_press(host: &mut dyn QuoteHost, target: &QuoteTarget, key: u64, tx: &mut Tx) {
    tx.instant();
    if host.quotes_for(target).comment.key() == Some(key) {
        // The card's toggle closes the editor with what was typed in it, as its tick would.
        host.quotes_for_mut(target).keep_typed();
        close_editor_for(host, target);
    } else {
        open_editor_for(host, target, key);
    }
}

fn on_quote_card_remove(host: &mut dyn QuoteHost, target: &QuoteTarget, key: u64) {
    host.quotes_for_mut(target).remove(key);
}

pub fn chip_key(key: u64) -> String {
    format!("quote-chip-{key}")
}

pub fn chip_key_for(target: &QuoteTarget, key: u64) -> String {
    match target {
        QuoteTarget::Composer => chip_key(key),
        QuoteTarget::Panel(target_key) => {
            let mut h = DefaultHasher::new();
            target_key.hash(&mut h);
            format!("quote-chip-{:x}-{key}", h.finish())
        }
    }
}

/// Opens the quote's comment editor from its card (`quoteComment.set(key)`), with no place in
/// the timeline.
pub fn open_editor(host: &mut dyn QuoteHost, key: u64) {
    open_editor_for(host, &QuoteTarget::Composer, key);
}

pub fn open_editor_for(host: &mut dyn QuoteHost, target: &QuoteTarget, key: u64) {
    super::editor::open_for(host, target, key, None);
}

/// Closes the quote's comment editor without focusing the composer.
pub fn close_editor(host: &mut dyn QuoteHost) {
    close_editor_for(host, &QuoteTarget::Composer);
}

pub fn close_editor_for(host: &mut dyn QuoteHost, target: &QuoteTarget) {
    super::editor::close_for(host, target, false);
}
