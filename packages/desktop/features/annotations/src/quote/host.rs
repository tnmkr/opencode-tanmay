//! The host boundary quoting and comment cards reach the app through.

use opencode_kit::client::Server;
use rune::Tx;
use rune_knobs::Knobs;

use super::{FollowUp, Quotes, SendResult};

/// Which composer/panel owns a set of pending quote cards and a quote editor.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum QuoteTarget {
    /// The main session composer.
    #[default]
    Composer,
    /// A plugin panel's own draft, keyed by the plugin (for example `"btw:<session>:<tab>"`).
    Panel(String),
}

impl QuoteTarget {
    pub fn is_composer(&self) -> bool {
        matches!(self, Self::Composer)
    }

    pub fn panel(key: impl Into<String>) -> Self {
        Self::Panel(key.into())
    }
}

/// Object-safe host boundary for timeline/terminal quoting, composer comment cards, and the
/// floating quote-comment editor.
///
/// Every state transition, polling entrypoint, and action operates on `&dyn QuoteHost` /
/// `&mut dyn QuoteHost`. Generic `H: QuoteHost + 'static` bounds appear only at `rune::El`
/// view/callback boundaries, delegating 1-line to non-generic handlers.
pub trait QuoteHost: opencode_kernel::AppEnv {
    /// Quote state (tracked read).
    fn quotes(&self) -> &Quotes;
    /// Quote state (tracked write — callers only invoke when mutating).
    fn quotes_mut(&mut self) -> &mut Quotes;

    /// The session ID whose composer can currently accept a quote (`None` for subagent sessions,
    /// shell mode, non-session routes, or while Settings covers the window).
    fn quote_session(&self) -> Option<&str>;

    /// Whether rendered Markdown file `(session, path)` is currently visible and rendered.
    fn markdown_quote_visible(&self, _session: &str, _path: &str) -> bool { false }

    /// Whether the routed session is currently working (chooses Send vs Steer/Queue label).
    fn quote_session_busy(&self) -> bool {
        false
    }

    /// Follow-up delivery preference while a session works (`Queue` or `Steer`).
    fn quote_follow_up(&self) -> FollowUp {
        FollowUp::Queue
    }

    /// Whether the alternate send action (`Ctrl+Return` / `Cmd+Return`) can send right now:
    /// routed to a session, no uploads in flight, and not opening a session.
    fn can_send_quote(&self) -> bool {
        self.quote_session().is_some()
    }

    /// Whether a browser, file, or review comment can be sent straight to the session right now
    /// (`mounted-session.ts:298`, `UP-137`): disabled on subagent/child sessions, shell mode,
    /// Settings, in-flight uploads, or while opening a session.
    fn can_send_comment(&self) -> bool {
        self.quote_session().is_some() && self.can_send_quote()
    }

    /// Sends a standalone prompt carrying only quote `key` (Desktop's `quote.send`).
    ///
    /// Returns:
    /// - `None` when nothing went (immediate failure),
    /// - `Some(None)` when it went locally with no server prompt id to wait on (fixture/story),
    /// - `Some(Some(id))` when it went out under prompt id `id` (settled via [`super::send_result`]).
    fn send_quote(&mut self, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        let _ = (key, from, tx);
        None
    }

    /// Sends a standalone browser, file, or review comment using the composer's default delivery
    /// (Send when idle; Steer or Queue matching the user's follow-up setting when busy; `UP-137`).
    fn send_comment(&mut self, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        let _ = (key, from, tx);
        None
    }

    /// Queries an already-known [`SendResult`] for prompt `id`, if settled synchronously.
    fn quote_send_result(&self, id: &str) -> Option<SendResult> {
        let _ = id;
        None
    }

    /// Deletes a failed prompt `id` from the outbox so only the quote editor's retry can resend it.
    fn delete_failed_quote_prompt(&mut self, id: &str) {
        let _ = id;
    }

    /// Whether the window is below Desktop's narrow (768 px) breakpoint.
    fn narrow(&self) -> bool {
        false
    }

    /// Live look-and-feel knobs (used for the quote editor's side-switch glide spring).
    fn knobs(&self) -> &Knobs;

    /// Whether quoting without a comment should move focus to the composer.
    fn auto_focus_composer(&self, tx: &Tx) -> bool {
        !session_view::style::touch_controls() || tx.by_keys()
    }

    /// Updates whether the session composer holds keyboard focus.
    fn set_composer_focused(&mut self, focused: bool) {
        let _ = focused;
    }

    /// Live OpenCode server connection for `@` file path searches (`/api/fs/find`), or `None`
    /// in fixture mode.
    fn live_server(&self) -> Option<Server> {
        None
    }

    /// Active workspace directory for `@` file path searches.
    fn active_directory(&self) -> String {
        String::new()
    }

    /// Searches local/fixture paths for `@` mentions when [`Self::live_server`] is `None`.
    fn search_local_paths(&self, query: &str, limit: usize) -> Vec<String> {
        let _ = (query, limit);
        Vec::new()
    }

    /// Composer file-comment card currently highlighted as active (`line_comments.active_card`).
    fn active_line_comment_card(&self) -> Option<u64> {
        None
    }

    /// Handles clicking a file-comment card `key` in the composer ([`super::cards::chips`]).
    fn open_line_comment_card(&mut self, key: u64, tx: &mut Tx) {
        let _ = (key, tx);
    }

    /// Handles removing a file-comment card `key` from the composer ([`super::cards::chips`]).
    fn remove_line_comment_card(&mut self, key: u64) {
        self.quotes_mut().remove(key);
    }

    /// Handles clicking a plugin note card (e.g. a browser element/page comment) to reveal its source.
    fn open_note_card(&mut self, origin: &str, href: &str, tx: &mut Tx) {
        let _ = (origin, href, tx);
    }

    // ---- target-aware dispatch (defaults preserve main-composer behavior) ----

    fn quotes_for(&self, target: &QuoteTarget) -> &Quotes {
        let _ = target;
        self.quotes()
    }

    fn quotes_for_mut(&mut self, target: &QuoteTarget) -> &mut Quotes {
        let _ = target;
        self.quotes_mut()
    }

    fn quote_session_for(&self, target: &QuoteTarget) -> Option<&str> {
        target.is_composer().then(|| self.quote_session()).flatten()
    }

    fn quote_session_busy_for(&self, target: &QuoteTarget) -> bool {
        target.is_composer() && self.quote_session_busy()
    }

    fn quote_follow_up_for(&self, target: &QuoteTarget) -> FollowUp {
        if target.is_composer() { self.quote_follow_up() } else { FollowUp::Queue }
    }

    fn can_send_quote_for(&self, target: &QuoteTarget) -> bool {
        target.is_composer() && self.can_send_quote()
    }

    fn send_quote_for(&mut self, target: &QuoteTarget, key: u64, from: Option<&str>, tx: &mut Tx) -> Option<Option<String>> {
        if target.is_composer() { self.send_quote(key, from, tx) } else { let _ = (key, from, tx); None }
    }

    fn quote_send_result_for(&self, target: &QuoteTarget, id: &str) -> Option<SendResult> {
        if target.is_composer() { self.quote_send_result(id) } else { let _ = id; None }
    }

    fn delete_failed_quote_prompt_for(&mut self, target: &QuoteTarget, id: &str) {
        if target.is_composer() {
            self.delete_failed_quote_prompt(id);
        }
    }

    fn auto_focus_composer_for(&self, target: &QuoteTarget, tx: &Tx) -> bool {
        target.is_composer() && self.auto_focus_composer(tx)
    }

    fn set_composer_focused_for(&mut self, target: &QuoteTarget, focused: bool) {
        if target.is_composer() {
            self.set_composer_focused(focused);
        }
    }

    /// Whether a plugin panel quote's source node is still mounted and visible.
    fn plugin_quote_visible(&self, target: &QuoteTarget, session: &str, owner: &str, scroll_key: &str) -> bool {
        let _ = (target, session, owner, scroll_key);
        false
    }
}
