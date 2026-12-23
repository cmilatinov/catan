//! The chat of a game: what the players say, and a log of every action. It starts empty with
//! each game, also for a player who rejoins one.

use std::collections::VecDeque;

use calyx_engine::input::{Input, InputState};

use crate::rules::{GameState, PlayerColor, PlayerId};

mod log;
pub(super) use log::describe;

/// The text field a message is typed in. The chat is open while it has the keyboard.
pub(super) const CHAT_INPUT: &str = "catan-chat";
/// The keys that open the chat.
const OPEN_ACTION: &str = "open_chat";
/// The most entries the chat keeps. The oldest make room for new ones.
const MOST_ENTRIES: usize = 300;
/// How many points of scroll move the chat by one entry.
const SCROLL_PER_ENTRY: f32 = 25.0;

/// What is so far in the chat on this screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Chat {
    entries: VecDeque<Entry>,
    /// The message being typed.
    draft: String,
    open: bool,
    /// How many of the newest entries are scrolled out of sight.
    scrolled: f32,
}

/// One message or logged action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) parts: Vec<Part>,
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

    pub(super) fn draft(&self) -> &str {
        &self.draft
    }

    /// The entries in sight or above it, from the newest up.
    pub(super) fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev().skip(self.scrolled as usize)
    }

    /// Adds what `player` said.
    pub(super) fn say(&mut self, state: &GameState, player: PlayerId, text: &str) {
        let entry = Entry::default().name(state, player);
        self.add(entry.part(format!(": {text}"), Tone::Said));
    }

    /// Adds `entry` at the bottom. What a player scrolled back to stays in sight.
    pub(super) fn add(&mut self, entry: Entry) {
        if self.scrolled >= 1.0 {
            self.scrolled += 1.0;
        }
        self.entries.push_back(entry);
        if self.entries.len() > MOST_ENTRIES {
            self.entries.pop_front();
        }
        self.scroll(0.0);
    }

    /// Opens the chat with its keys, takes what is typed, scrolls while the pointer is `over`
    /// the open chat, and returns a message to send.
    pub(super) fn update(
        &mut self,
        input: &Input,
        focus: &mut InputState,
        over: bool,
    ) -> Option<String> {
        if input.action(OPEN_ACTION).just_pressed() {
            focus.focus_hud(CHAT_INPUT);
        }
        self.open = input.hud_focused(CHAT_INPUT);
        if !self.open {
            self.scrolled = 0.0;
        } else if over {
            self.scroll(input.scroll_delta().y / SCROLL_PER_ENTRY);
        }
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

    /// Scrolls `entries` up, and no further than the oldest one.
    fn scroll(&mut self, entries: f32) {
        let most = self.entries.len().saturating_sub(1) as f32;
        self.scrolled = (self.scrolled + entries).clamp(0.0, most);
    }

    #[cfg(test)]
    pub(super) fn texts(&self) -> Vec<String> {
        self.entries.iter().map(Entry::text).collect()
    }
}

#[cfg(test)]
mod tests;
