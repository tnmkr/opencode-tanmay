//! Restoring a panel's pending quotes from its plugin store.

use opencode_kit::model::{PromptComment, Quote};

use super::{Quotes, machine};

impl Quotes {
    /// Replaces the pending cards with persisted quotes (for example a `/btw` tab restored from
    /// its plugin store), closing any open editor and resetting selection/toolbar state.
    pub fn restore_quotes(&mut self, quotes: Vec<Quote>) {
        self.items.clear();
        self.comment = machine::Comment::Closed;
        self.toolbar = machine::Toolbar::Idle;
        self.selection = None;
        *self.placed.borrow_mut() = None;
        for quote in quotes {
            self.push_from(PromptComment::Quote(quote), Vec::new());
        }
    }
}
