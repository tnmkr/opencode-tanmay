//! Desktop host adapter for `opencode-feature-annotations::quote` (`features/annotations`).

pub use opencode_feature_annotations::quote::*;

#[cfg(all(not(target_arch = "wasm32"), feature = "stories"))]
mod card_stories;
#[cfg(all(not(target_arch = "wasm32"), feature = "stories"))]
mod stories;

use std::collections::HashMap;

use opencode_kit::client::Server;
use opencode_kit::model::PromptComment;
use rune::Tx;
use rune_knobs::Knobs;

use crate::{App, Route, Source};

pub(crate) static QUOTE: opencode_kernel::Slot<Quotes> = opencode_kernel::Slot::new();

/// One quote shown in a plugin panel's composer (for example `/btw`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PanelQuoteItem {
    pub text: String,
    pub comment: String,
}

pub(crate) struct PanelQuoteEntry {
    pub plugin: String,
    pub session: String,
    pub tab_key: String,
    pub busy: bool,
    pub quotes: Quotes,
    pub pending_send: Vec<PanelQuoteItem>,
}

impl Default for PanelQuoteEntry {
    fn default() -> Self {
        Self {
            plugin: String::new(),
            session: String::new(),
            tab_key: String::new(),
            busy: false,
            quotes: Quotes::default(),
            pending_send: Vec::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct PanelQuotes {
    pub entries: HashMap<String, PanelQuoteEntry>,
    fallback: Quotes,
    /// Last persisted-content stamp per target, for firing `PanelQuotes.Changed` to the plugin.
    pub versions: HashMap<String, u64>,
}

impl PanelQuotes {
    fn get(&self, target: &str) -> &Quotes {
        self.entries.get(target).map_or(&self.fallback, |entry| &entry.quotes)
    }

    fn get_mut(&mut self, target: &str) -> &mut Quotes {
        &mut self.entries.entry(target.to_owned()).or_default().quotes
    }
}

pub(crate) static PANEL_QUOTES: opencode_kernel::Slot<PanelQuotes> = opencode_kernel::Slot::new();

pub(crate) fn panel_register(app: &mut App, target: &str, plugin: &str, session: &str, tab_key: &str) {
    let waker = app.plugins.waker.clone();
    {
        let slot = app.kernel.slots.get_mut(&PANEL_QUOTES);
        let entry = slot.entries.entry(target.to_owned()).or_default();
        if entry.plugin != plugin || entry.session != session || entry.tab_key != tab_key {
            // A different tab/session took this key: start clean.
            if !entry.plugin.is_empty() && (entry.plugin != plugin || entry.session != session || entry.tab_key != tab_key) {
                entry.quotes = Quotes::default();
                entry.pending_send.clear();
                entry.busy = false;
            }
            entry.plugin = plugin.to_owned();
            entry.session = session.to_owned();
            entry.tab_key = tab_key.to_owned();
        }
    }
    if let Some(waker) = waker {
        crate::quote::setup_for(app, &QuoteTarget::Panel(target.to_owned()), waker);
    }
}

pub(crate) fn panel_remove(app: &mut App, target: &str) {
    let slot = app.kernel.slots.get_mut(&PANEL_QUOTES);
    slot.entries.remove(target);
    slot.versions.remove(target);
}

pub(crate) fn panel_clear_plugin(app: &mut App, plugin: &str) {
    let slot = app.kernel.slots.get_mut(&PANEL_QUOTES);
    let removed: Vec<String> = slot.entries.iter().filter(|(_, e)| e.plugin == plugin).map(|(k, _)| k.clone()).collect();
    slot.entries.retain(|_, entry| entry.plugin != plugin);
    for key in removed {
        slot.versions.remove(&key);
    }
}

pub(crate) fn panel_set_busy(app: &mut App, target: &str, busy: bool) {
    if let Some(entry) = app.kernel.slots.get_mut(&PANEL_QUOTES).entries.get_mut(target) {
        entry.busy = busy;
    }
}

pub(crate) fn panel_target_session(app: &App, target: &str) -> Option<String> {
    app.kernel.slots.get(&PANEL_QUOTES).entries.get(target).map(|entry| entry.session.clone())
}

pub(crate) fn panel_targets(app: &App) -> Vec<String> {
    app.kernel.slots.get(&PANEL_QUOTES).entries.keys().cloned().collect()
}

pub(crate) fn panel_quotes_version(app: &App, target: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let Some(entry) = app.kernel.slots.get(&PANEL_QUOTES).entries.get(target) else {
        return 0;
    };
    entry.busy.hash(&mut h);
    entry.quotes.revision().hash(&mut h);
    for item in &entry.quotes.items {
        if let Some(q) = item.quote() {
            q.text.hash(&mut h);
            q.comment.hash(&mut h);
        }
    }
    h.finish()
}

fn quote_items(comments: Vec<PromptComment>) -> Vec<PanelQuoteItem> {
    comments
        .into_iter()
        .filter_map(|c| c.quote().cloned())
        .map(|q| PanelQuoteItem { text: q.text, comment: q.comment.unwrap_or_default() })
        .collect()
}

pub(crate) fn panel_quotes_list(app: &App, target: &str) -> Vec<PanelQuoteItem> {
    let Some(entry) = app.kernel.slots.get(&PANEL_QUOTES).entries.get(target) else {
        return Vec::new();
    };
    // `quotes()` includes a comment still typed in the open editor, so a persisted draft keeps
    // what the user typed even before Return saves it.
    quote_items(entry.quotes.quotes())
}

/// Content stamp for persistence notifications: pending quote texts and their comments
/// (including an open editor's draft comment). Unlike [`panel_quotes_version`], this ignores
/// editor-open/busy flags, so the plugin only writes its store when the cards themselves change.
pub(crate) fn panel_quotes_content_version(app: &App, target: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let Some(entry) = app.kernel.slots.get(&PANEL_QUOTES).entries.get(target) else {
        return 0;
    };
    let mut h = DefaultHasher::new();
    for comment in entry.quotes.quotes() {
        if let Some(q) = comment.quote() {
            q.text.hash(&mut h);
            q.comment.hash(&mut h);
        }
    }
    h.finish()
}

pub(crate) fn panel_restore(app: &mut App, target: &str, quotes: Vec<PanelQuoteItem>, tx: &mut Tx) {
    let slot = app.kernel.slots.get_mut(&PANEL_QUOTES);
    let Some(entry) = slot.entries.get_mut(target) else { return };
    let items = quotes
        .into_iter()
        .filter(|q| !q.text.trim().is_empty())
        .map(|q| opencode_kit::model::Quote {
            text: q.text,
            comment: (!q.comment.trim().is_empty()).then_some(q.comment),
            source: None,
        })
        .collect();
    entry.quotes.restore_quotes(items);
    tx.instant();
}

/// The pending quotes including a comment still typed in the open editor, for a send.
pub(crate) fn panel_quotes_snapshot(app: &App, target: &str) -> Vec<PanelQuoteItem> {
    let Some(entry) = app.kernel.slots.get(&PANEL_QUOTES).entries.get(target) else {
        return Vec::new();
    };
    quote_items(entry.quotes.quotes())
}

pub(crate) fn panel_drain(app: &mut App, target: &str, tx: &mut Tx) {
    let slot = app.kernel.slots.get_mut(&PANEL_QUOTES);
    let Some(entry) = slot.entries.get_mut(target) else { return };
    entry.quotes.take();
    entry.quotes.keep_typed();
    tx.instant();
}

pub(crate) fn panel_pending_send(app: &App, target: &str) -> Vec<PanelQuoteItem> {
    app.kernel.slots.get(&PANEL_QUOTES)
        .entries
        .get(target)
        .map(|entry| entry.pending_send.clone())
        .unwrap_or_default()
}

pub(crate) fn panel_take_send(app: &mut App, target: &str, tx: &mut Tx) {
    if let Some(entry) = app.kernel.slots.get_mut(&PANEL_QUOTES).entries.get_mut(target) {
        entry.pending_send.clear();
        tx.instant();
    }
}

pub(crate) fn panel_marks(app: &App) -> Vec<rune::TextMark> {
    let targets = panel_targets(app);
    let mut out = Vec::new();
    for target in targets {
        out.extend(crate::quote::marks_for(app, &QuoteTarget::Panel(target)));
    }
    out
}

/// Polls every sidechat quote target (selection settle, editor close/mention fetch).
pub(crate) fn poll_panels(app: &mut App, now: f64, tx: &mut Tx) -> bool {
    let targets = panel_targets(app);
    let mut changed = false;
    for target in targets {
        let qt = QuoteTarget::Panel(target.clone());
        if app.quote_session_for(&qt).is_none() {
            // A hidden panel keeps its pending cards, but closes its floating editor and toolbar;
            // keep a comment typed in that editor with its card before closing.
            let has_editor = app.quotes_for(&qt).comment.key().is_some();
            if has_editor {
                app.quotes_for_mut(&qt).keep_typed();
                crate::quote::editor::close_for(app, &qt, false);
                changed = true;
            }
        }
        changed |= crate::quote::poll_for(app, &qt, now, tx);
    }
    // Persist quote-card changes to the owning plugin's store via `PanelQuotes.Changed`.
    let mut notify: Vec<(String, String)> = Vec::new();
    for target in panel_targets(app) {
        let version = panel_quotes_content_version(app, &target);
        let plugin = app.kernel.slots.get(&PANEL_QUOTES).entries.get(&target).map(|e| e.plugin.clone());
        let prev = app.kernel.slots.get(&PANEL_QUOTES).versions.get(&target).copied();
        if prev != Some(version) {
            app.kernel.slots.get_mut(&PANEL_QUOTES).versions.insert(target.clone(), version);
            if let Some(plugin) = plugin {
                notify.push((plugin, target));
            }
        }
    }
    for (plugin, target) in notify {
        if let Some(i) = app.plugins.list.iter().position(|p| p.manifest.id == plugin && p.running()) {
            let _ = crate::plugin_host::fire_named(
                app,
                i,
                "PanelQuotes.Changed",
                rune_psychoscript::Data::String(target),
            );
        }
    }
    changed
}

/// Per-session expanded quote-card sets (`"Show more"` on sent prompts), isolated from global
/// [`QUOTE`] composer edits so expanding quotes in Session B produces zero stamp changes in
/// Session A and composer quote drafts never invalidate timeline regions.
#[derive(Default)]
pub(crate) struct QuoteMore {
    open: std::collections::HashSet<String>,
    session_vers: std::collections::HashMap<String, u64>,
    fallback: u64,
}

#[cfg(feature = "perf-monitor")]
impl QuoteMore {
    pub(crate) fn estimated_bytes(&self) -> usize {
        let open_b = self
            .open
            .capacity()
            .saturating_mul(std::mem::size_of::<String>() + 1)
            .saturating_add(self.open.iter().fold(0usize, |a, s| a.saturating_add(s.capacity())));
        let vers_b = self
            .session_vers
            .capacity()
            .saturating_mul(std::mem::size_of::<(String, u64)>() + 1)
            .saturating_add(
                self.session_vers
                    .keys()
                    .fold(0usize, |a, s| a.saturating_add(s.capacity())),
            );
        open_b.saturating_add(vers_b)
    }
}

pub(crate) static QUOTE_MORE: opencode_kernel::Slot<QuoteMore> = opencode_kernel::Slot::new();

pub(crate) fn open_more(app: &mut App, session: Option<&str>, id: String) {
    if app.kernel.slots.try_untracked(&QUOTE_MORE).is_some_and(|m| m.open.contains(&id)) {
        return;
    }
    let m = app.kernel.slots.get_or_default(&QUOTE_MORE);
    if m.open.insert(id) {
        match session.filter(|s| !s.is_empty()) {
            Some(sid) => {
                if let Some(v) = m.session_vers.get_mut(sid) {
                    *v = v.wrapping_add(1);
                } else {
                    m.session_vers.insert(sid.to_owned(), 1);
                }
            }
            None => m.fallback = m.fallback.wrapping_add(1),
        }
    }
}

#[inline]
pub(crate) fn is_more_open(app: &App, id: &str) -> bool {
    app.kernel.slots.try_untracked(&QUOTE_MORE).is_some_and(|m| m.open.contains(id))
}

#[inline]
pub(crate) fn more_session_stamp(app: &App, session: &str) -> u64 {
    let Some(m) = app.kernel.slots.try_untracked(&QUOTE_MORE) else {
        return 0;
    };
    let sv = m.session_vers.get(session).copied().unwrap_or(0);
    if m.fallback == 0 {
        sv
    } else {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        (sv, m.fallback).hash(&mut h);
        h.finish()
    }
}

impl QuoteHost for App {
    fn quotes(&self) -> &Quotes {
        self.kernel.slots.get(&QUOTE)
    }

    fn quotes_mut(&mut self) -> &mut Quotes {
        self.kernel.slots.get_mut(&QUOTE)
    }

    fn quote_session(&self) -> Option<&str> {
        let Route::Session { id, .. } = &*self.route else { return None };
        let child = self.session_untracked(id).is_some_and(|i| i.parent.is_some());
        (!child && !self.kernel.slots.get(&crate::add_menu::ADD_MENU).shell() && !self.settings_open()).then_some(id.as_str())
    }

    fn markdown_quote_visible(&self, session: &str, path: &str) -> bool {
        self.active_session_id() == Some(session)
            && crate::files::split::ready_module(self).is_some_and(|m| (m.markdown_quote_visible)(self, session, path))
    }

    fn quote_session_busy(&self) -> bool {
        matches!(&*self.route, Route::Session { id, .. } if self.busy(id))
    }

    fn quote_follow_up(&self) -> FollowUp {
        match self.settings.follow_up {
            crate::settings::FollowUp::Queue => FollowUp::Queue,
            crate::settings::FollowUp::Steer => FollowUp::Steer,
        }
    }

    fn can_send_quote(&self) -> bool {
        let Route::Session { id, .. } = &*self.route else { return false };
        let active_server = crate::servers::runtime::active(self);
        !self.composer_ext.attach.has_pending_uploads_for(active_server, Some(id.as_str()))
            && !self.composer_ext.attach.has_pending_reads_for(active_server, Some(id.as_str()))
            && self.opening.is_none()
    }

    fn send_quote(&mut self, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        App::send_quote(self, key, from, tx)
    }

    fn send_comment(&mut self, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        App::send_comment(self, key, false, from, tx)
    }

    fn quote_send_result(&self, id: &str) -> Option<SendResult> {
        self.send_result(id)
    }

    fn delete_failed_quote_prompt(&mut self, id: &str) {
        self.outbox_action(id, "outbox-delete");
    }

    fn narrow(&self) -> bool {
        App::narrow(self)
    }

    fn knobs(&self) -> &Knobs {
        &self.diag.knobs
    }

    fn auto_focus_composer(&self, tx: &Tx) -> bool {
        crate::auto_focus_composer(tx)
    }

    fn set_composer_focused(&mut self, focused: bool) {
        self.composer.focused = focused;
    }

    fn live_server(&self) -> Option<Server> {
        match &*self.source {
            Source::Live { server, .. } => Some(server.clone()),
            Source::Fixture => None,
        }
    }

    fn active_directory(&self) -> String {
        self.composer_directory()
    }

    fn search_local_paths(&self, query: &str, limit: usize) -> Vec<String> {
        self.kernel.slots.get(&crate::mentions::MENTIONS).local_paths(query, limit)
    }

    fn active_line_comment_card(&self) -> Option<u64> {
        self.active_line_comment_card_key()
    }

    fn open_line_comment_card(&mut self, key: u64, tx: &mut Tx) {
        App::open_line_comment_card(self, key, tx);
    }

    fn remove_line_comment_card(&mut self, key: u64) {
        App::remove_line_comment_card(self, key);
    }

    fn open_note_card(&mut self, origin: &str, href: &str, tx: &mut Tx) {
        #[cfg(not(target_arch = "wasm32"))]
        if origin == "browser" {
            self.reveal_browser_note_href(href, tx);
        }
        let _ = (origin, href, tx);
    }

    fn quotes_for(&self, target: &QuoteTarget) -> &Quotes {
        match target {
            QuoteTarget::Composer => self.kernel.slots.get(&QUOTE),
            QuoteTarget::Panel(key) => self.kernel.slots.get(&PANEL_QUOTES).get(key),
        }
    }

    fn quotes_for_mut(&mut self, target: &QuoteTarget) -> &mut Quotes {
        match target {
            QuoteTarget::Composer => self.kernel.slots.get_mut(&QUOTE),
            QuoteTarget::Panel(key) => self.kernel.slots.get_mut(&PANEL_QUOTES).get_mut(key),
        }
    }

    fn quote_session_for(&self, target: &QuoteTarget) -> Option<&str> {
        match target {
            QuoteTarget::Composer => QuoteHost::quote_session(self),
            QuoteTarget::Panel(key) => {
                let entry = self.kernel.slots.get(&PANEL_QUOTES).entries.get(key)?;
                let root = self.panel_root(&entry.session);
                (self.panel_session_id() == Some(root)
                    && crate::plugin_host::services::ui::panel_state(self, &entry.plugin, &entry.tab_key, &entry.session) == 3)
                    .then_some(entry.session.as_str())
            }
        }
    }

    fn quote_session_busy_for(&self, target: &QuoteTarget) -> bool {
        match target {
            QuoteTarget::Composer => QuoteHost::quote_session_busy(self),
            QuoteTarget::Panel(key) => self.kernel.slots.get(&PANEL_QUOTES).entries.get(key).is_some_and(|e| e.busy),
        }
    }

    fn can_send_quote_for(&self, target: &QuoteTarget) -> bool {
        match target {
            QuoteTarget::Composer => QuoteHost::can_send_quote(self),
            QuoteTarget::Panel(key) => {
                self.kernel.slots.get(&PANEL_QUOTES).entries.get(key).is_some_and(|e| !e.busy)
                    && self.quote_session_for(target).is_some()
            }
        }
    }

    fn send_quote_for(&mut self, target: &QuoteTarget, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        match target {
            QuoteTarget::Composer => QuoteHost::send_quote(self, key, from, tx),
            QuoteTarget::Panel(target_key) => {
                let plugin = {
                    let slot = self.kernel.slots.get_mut(&PANEL_QUOTES);
                    let entry = slot.entries.get_mut(target_key)?;
                    let quote = entry.quotes.items.iter().find(|q| q.key == key)?.quote()?.clone();
                    let item = PanelQuoteItem { text: quote.text, comment: quote.comment.unwrap_or_default() };
                    entry.pending_send.clear();
                    entry.pending_send.push(item);
                    entry.plugin.clone()
                };
                let fired = self
                    .plugins
                    .list
                    .iter()
                    .position(|p| p.manifest.id == plugin && p.running())
                    .is_some_and(|i| {
                        crate::plugin_host::fire_named(
                            self,
                            i,
                            "PanelQuotes.SendRequested",
                            rune_psychoscript::Data::String(target_key.clone()),
                        )
                    });
                if !fired {
                    if let Some(entry) = self.kernel.slots.get_mut(&PANEL_QUOTES).entries.get_mut(target_key) {
                        entry.pending_send.clear();
                    }
                    return None;
                }
                tx.instant();
                Some(None)
            }
        }
    }

    fn quote_send_result_for(&self, target: &QuoteTarget, id: &str) -> Option<SendResult> {
        match target {
            QuoteTarget::Composer => QuoteHost::quote_send_result(self, id),
            QuoteTarget::Panel(_) => None,
        }
    }

    fn delete_failed_quote_prompt_for(&mut self, target: &QuoteTarget, id: &str) {
        if target.is_composer() {
            QuoteHost::delete_failed_quote_prompt(self, id);
        }
    }

    fn auto_focus_composer_for(&self, target: &QuoteTarget, tx: &Tx) -> bool {
        match target {
            QuoteTarget::Composer => QuoteHost::auto_focus_composer(self, tx),
            QuoteTarget::Panel(_) => false,
        }
    }

    fn set_composer_focused_for(&mut self, target: &QuoteTarget, focused: bool) {
        if target.is_composer() {
            QuoteHost::set_composer_focused(self, focused);
        }
    }

    fn plugin_quote_visible(&self, target: &QuoteTarget, session: &str, owner: &str, scroll_key: &str) -> bool {
        let _ = (owner, scroll_key);
        match target {
            QuoteTarget::Composer => false,
            QuoteTarget::Panel(key) => {
                let Some(entry) = self.kernel.slots.get(&PANEL_QUOTES).entries.get(key) else { return false };
                let root = self.panel_root(&entry.session);
                entry.session == session
                    && self.panel_session_id() == Some(root)
                    && crate::plugin_host::services::ui::panel_state(self, &entry.plugin, &entry.tab_key, &entry.session) == 3
            }
        }
    }
}

pub(crate) fn markdown_quote_visible_impl(s: &App, session: &str, path: &str) -> bool {
    if !crate::files::markdown::is_markdown(path) { return false; }
    let Some(ws) = s.kernel.slots.get(&crate::files::FILES).sessions.get(session) else { return false };
    if !crate::files::markdown::shows_rendered(ws, path) { return false; }
    let matches = |key: &str| key.strip_prefix("file://") == Some(path)
        || key.strip_prefix("file:").and_then(crate::files::data::file_tab_path).as_deref() == Some(path);
    let Some(st) = s.kernel.slots.get(&crate::panels::SIDE).sessions.get(s.panel_root(session)) else { return false };
    let tabs = &st.tab_state.tabs;
    if s.narrow() {
        if !s.narrow_view().starts_with("file") || ws.narrow == crate::files::narrow::NarrowFiles::Browse { return false; }
        let is_file = |k: &str| k.starts_with("file:") && k != crate::files::data::OPEN_TAB_KEY;
        return tabs.active.as_deref().filter(|k| is_file(k) && tabs.all.iter().any(|t| t == k))
            .or_else(|| tabs.all.iter().map(String::as_str).find(|k| is_file(k)))
            .is_some_and(matches);
    }
    let pane_matches = |pane: crate::panels::SessionPane| {
        crate::panels::tabs::session_pane_tab(tabs, pane)
            .filter(|k| tabs.all.iter().any(|t| t == k))
            .or_else(|| (pane != crate::panels::SessionPane::Side).then(|| tabs.all.iter().map(String::as_str).find(|k| crate::panels::tabs::session_tab_pane(tabs, k) == pane))?)
            .is_some_and(matches)
    };
    let in_side = (s.side_open() || s.fixture_run.stage.is_some())
        && (pane_matches(crate::panels::SessionPane::Side) || pane_matches(crate::panels::SessionPane::Split)
            || s.active_file_tab().is_some_and(|(sid, p)| sid == session && p.as_deref() == Some(path)));
    in_side || (s.bottom_open() && pane_matches(crate::panels::SessionPane::Bottom))
}