//! The chat of a game: what the players say, and a log of every action. It starts empty with
//! each game, also for a player who rejoins one.

use std::collections::VecDeque;

use calyx_engine::input::{Input, InputState};

use super::screens::Wrapping;
use crate::rules::{GameState, PlayerColor, PlayerId};

mod log;
pub(super) use log::describe;

/// The text field a message is typed in. The chat is open while it has the keyboard.
pub(super) const CHAT_INPUT: &str = "catan-chat";
/// The keys that open the chat.
const OPEN_ACTION: &str = "open_chat";
/// The most entries the chat keeps. The oldest make room for new ones.
const MOST_ENTRIES: usize = 300;

/// What is so far in the chat on this screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Chat {
    entries: VecDeque<Entry>,
    /// The message being typed.
    draft: String,
    open: bool,
}

/// One message or logged action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) parts: Vec<Part>,
    pub(super) wrapping: Wrapping,
}

/// A stretch of an entry in one look. It carries the spaces to the parts around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) text: String,
    pub(super) tone: Tone,
}

/// What a part of an entry is, which decides how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    /// The name of the player with this color.
    Player { color: PlayerColor },
    /// What a player said.
    Said,
    /// What a player or the game did.
    Action,
}

impl Entry {
    /// The entry with the name of `player` after it.
    fn name(self, state: &GameState, player: PlayerId) -> Self {
        let player = state.player(player);
        let color = player.color;
        self.part(player.name.clone(), Tone::Player { color })
    }

    /// The entry with `text` about an action after it.
    fn action(self, text: impl Into<String>) -> Self {
        self.part(text.into(), Tone::Action)
    }

    fn part(mut self, text: String, tone: Tone) -> Self {
        self.parts.push(Part { text, tone });
        self
    }

    #[cfg(test)]
    pub(super) fn text(&self) -> String {
        self.parts.iter().map(|part| part.text.as_str()).collect()
    }
}

impl Chat {
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// Shows the chat closed, once something else takes the keyboard from its field.
    pub(super) fn close(&mut self) {
        self.open = false;
    }

    pub(super) fn draft(&self) -> &str {
        &self.draft
    }

    /// The entries from the oldest to the newest.
    pub(super) fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Adds what `player` said.
    pub(super) fn say(&mut self, state: &GameState, player: PlayerId, text: &str) {
        let entry = Entry::default().name(state, player);
        self.add(entry.part(format!(": {text}"), Tone::Said));
    }

    /// Adds `entry` at the bottom.
    pub(super) fn add(&mut self, entry: Entry) {
        self.entries.push_back(entry);
        if self.entries.len() > MOST_ENTRIES {
            self.entries.pop_front();
        }
    }

    /// Opens the chat with its keys, takes what is typed and returns a message to send.
    pub(super) fn update(&mut self, input: &Input, focus: &mut InputState) -> Option<String> {
        if input.action(OPEN_ACTION).just_pressed() {
            focus.focus_hud(CHAT_INPUT);
        }
        self.open = input.hud_focused(CHAT_INPUT);
        if let Some(message) = input.hud_submitted(CHAT_INPUT) {
            self.draft.clear();
            let message = message.trim();
            return (!message.is_empty()).then(|| message.to_owned());
        }
        if let Some(text) = input.hud_text(CHAT_INPUT) {
            text.clone_into(&mut self.draft);
        }
        None
    }

    /// This chat while its field has the keyboard.
    #[cfg(test)]
    pub(super) fn opened(self) -> Self {
        Self { open: true, ..self }
    }

    #[cfg(test)]
    pub(super) fn texts(&self) -> Vec<String> {
        self.entries.iter().map(Entry::text).collect()
    }
}

#[cfg(test)]
mod tests;
