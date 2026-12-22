//! Playing the active player's development cards, which they drag up out of their hand.
//!
//! A knight hands over to the robber move and road building to free road placement on the
//! board, which the turn panel and `pieces` already handle. Year of plenty and monopoly
//! open a dialog first, where the player clicks resource cards in a row: two for year of
//! plenty, the same one twice if they like, and one for monopoly. Every play is an action
//! the session sends to the game, so only what the rules accept is played. Other players
//! only ever see a card count, on the scoreboard.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{Action, DevelopmentCard, Event, GameState, Phase, Resource, ResourceCounts};

use super::hand::{CardFace, CardId};
use super::screens::{dialog_title, resource_name, ResourceRow, RowCards, Screen};
use super::style::{GOLD, LABEL, MUTED, NOTE, STATUS};

const WIDTH: f32 = 520.0;
const ROW_TOP: f32 = 104.0;
const ROW_CARD_WIDTH: f32 = 86.0;
const BUTTON_HEIGHT: f32 = 42.0;
const BUTTON_WIDTH: f32 = 150.0;

/// The row year of plenty picks its cards from.
const PLENTY_ROW: ResourceRow = ResourceRow {
    name: "development-plenty",
};
/// The row monopoly names its resource from.
const MONOPOLY_ROW: ResourceRow = ResourceRow {
    name: "development-monopoly",
};

/// The dialog of a development card being played, opened on the turn it was played on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct DevelopmentDialog {
    view: DialogView,
    opened_on_turn: u64,
}

/// What the dialog shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum DialogView {
    #[default]
    Closed,
    /// The player picks the cards year of plenty takes from the bank.
    YearOfPlenty { picked: ResourceCounts },
    /// The player names the resource monopoly takes.
    Monopoly,
    /// Monopoly took `count` cards of `resource` from the other players.
    MonopolyTaken { resource: Resource, count: u32 },
}

/// What dragging a card out of the hand leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardPlay {
    /// The card cannot be played now.
    Refused,
    /// The card's dialog opened, which asks what it takes first.
    Dialog,
    /// The card plays at once.
    Act(Action),
}

/// A click in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DevelopmentClick {
    /// A resource card of the row: one more card of it for year of plenty, or the
    /// resource for monopoly.
    Pick(Resource),
    Button(DialogButton),
}

/// A button of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogButton {
    /// Drops the picked year of plenty cards.
    Clear,
    /// Takes the picked year of plenty cards.
    Take,
    /// Leaves the dialog without playing the card.
    Back,
    /// Closes the monopoly result.
    Close,
}

impl DialogButton {
    const ALL: [Self; 4] = [Self::Clear, Self::Take, Self::Back, Self::Close];

    /// The button's HUD id.
    fn id(self) -> String {
        match self {
            Self::Clear => "catan-development-clear".to_owned(),
            Self::Take => "catan-development-take".to_owned(),
            Self::Back => "catan-development-back".to_owned(),
            Self::Close => "catan-development-close".to_owned(),
        }
    }
}

impl DevelopmentClick {
    /// The click of the last HUD frame, if any.
    fn clicked(input: &Input) -> Option<Self> {
        let button = DialogButton::ALL
            .into_iter()
            .find(|button| input.hud_clicked(&button.id()))
            .map(Self::Button);
        let row = PLENTY_ROW
            .clicked(input)
            .or_else(|| MONOPOLY_ROW.clicked(input));
        button.or_else(|| row.map(Self::Pick))
    }
}

impl DevelopmentDialog {
    /// Whether the dialog covers the screen, so other dialogs and board clicks wait.
    pub(super) fn is_open(&self) -> bool {
        self.view != DialogView::Closed
    }

    /// Carries out the dialog click of this frame and returns the action it asks the game
    /// for, if any.
    pub(super) fn update(&mut self, state: &GameState, input: &Input) -> Option<Action> {
        let click = DevelopmentClick::clicked(input)?;
        self.clicked(state, click)
    }

    /// Starts playing `card`, dragged out of the hand. A knight and road building play at
    /// once and continue on the board; year of plenty and monopoly open their dialog. A
    /// victory point is never played.
    pub(super) fn start(&mut self, state: &GameState, card: DevelopmentCard) -> CardPlay {
        self.follow(state);
        if self.is_open() || !state.playable_development_cards().contains(&card) {
            return CardPlay::Refused;
        }
        let player = state.active_player();
        self.opened_on_turn = state.turn_number();
        match card {
            DevelopmentCard::Knight => CardPlay::Act(Action::play_knight(player)),
            DevelopmentCard::RoadBuilding => CardPlay::Act(Action::play_road_building(player)),
            DevelopmentCard::YearOfPlenty => {
                self.view = DialogView::YearOfPlenty {
                    picked: ResourceCounts::default(),
                };
                CardPlay::Dialog
            }
            DevelopmentCard::Monopoly => {
                self.view = DialogView::Monopoly;
                CardPlay::Dialog
            }
            DevelopmentCard::VictoryPoint => CardPlay::Refused,
        }
    }

    /// Carries out `click` and returns the action it asks the game for, if any. The dialog
    /// moves on once the game applied the action; see [`Self::applied`].
    fn clicked(&mut self, state: &GameState, click: DevelopmentClick) -> Option<Action> {
        self.follow(state);
        let player = state.active_player();
        self.view = match (self.view, click) {
            (DialogView::YearOfPlenty { picked }, DevelopmentClick::Pick(resource)) => {
                DialogView::YearOfPlenty {
                    picked: pick_more(state, picked, resource),
                }
            }
            (DialogView::YearOfPlenty { .. }, DevelopmentClick::Button(DialogButton::Clear)) => {
                DialogView::YearOfPlenty {
                    picked: ResourceCounts::default(),
                }
            }
            (DialogView::YearOfPlenty { picked }, DevelopmentClick::Button(DialogButton::Take)) => {
                return Some(Action::play_year_of_plenty(player, picked));
            }
            (DialogView::Monopoly, DevelopmentClick::Pick(resource)) => {
                return Some(Action::play_monopoly(player, resource));
            }
            (
                DialogView::YearOfPlenty { .. } | DialogView::Monopoly,
                DevelopmentClick::Button(DialogButton::Back),
            ) => DialogView::Closed,
            (DialogView::MonopolyTaken { .. }, DevelopmentClick::Button(DialogButton::Close)) => {
                DialogView::Closed
            }
            (view, _) => view,
        };
        None
    }

    /// Follows an action the game applied with `events`: a card played from the dialog
    /// closes it, and monopoly shows what it took.
    pub(super) fn applied(&mut self, events: &[Event]) {
        for event in events {
            self.view = match (self.view, *event) {
                (DialogView::YearOfPlenty { .. }, Event::YearOfPlentyPlayed { .. }) => {
                    DialogView::Closed
                }
                (DialogView::Monopoly, Event::MonopolyPlayed { resource, .. }) => {
                    DialogView::MonopolyTaken {
                        resource,
                        count: monopoly_count(events),
                    }
                }
                (view, _) => view,
            };
        }
    }

    /// Closes the dialog once its turn is over or the game left the phases cards are
    /// played in, so it never shows one player's choice to the next.
    fn follow(&mut self, state: &GameState) {
        let in_turn = matches!(state.phase(), Phase::Roll | Phase::Main);
        if !in_turn || state.turn_number() != self.opened_on_turn {
            self.view = DialogView::Closed;
        }
    }

    /// The open dialog, or `None` while it is closed.
    pub(super) fn hud(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> Option<UiNodeHandle> {
        let mut dialog = *self;
        dialog.follow(state);
        match dialog.view {
            DialogView::Closed => None,
            DialogView::YearOfPlenty { picked } => {
                Some(year_of_plenty_view(ui, viewport, state, picked))
            }
            DialogView::Monopoly => Some(monopoly_view(ui, viewport, state)),
            DialogView::MonopolyTaken { resource, count } => {
                Some(monopoly_taken_view(ui, viewport, state, resource, count))
            }
        }
    }
}

/// Whether the active player may play `card` of their hand this turn: it is a
/// development card bought on an earlier turn, of a kind the rules let them play now.
pub(super) fn can_play(state: &GameState, card: CardId) -> bool {
    let CardFace::Development(kind) = card.face else {
        return false;
    };
    let copy = state
        .development_cards(state.active_player())
        .iter()
        .filter(|held| held.card == kind)
        .nth(card.copy as usize);
    copy.is_some_and(|held| held.bought_on_turn != state.turn_number())
        && state.playable_development_cards().contains(&kind)
}

/// Whether year of plenty may take one more `resource`: fewer than the cards it takes are
/// picked and the bank holds another.
fn can_pick(state: &GameState, picked: ResourceCounts, resource: Resource) -> bool {
    picked.total() < state.year_of_plenty_count()
        && picked.get(resource) < state.bank().get(resource)
}

fn pick_more(state: &GameState, mut picked: ResourceCounts, resource: Resource) -> ResourceCounts {
    if can_pick(state, picked, resource) {
        picked.add(resource, 1);
    }
    picked
}

/// How many cards monopoly took from the other players.
fn monopoly_count(events: &[Event]) -> u32 {
    events
        .iter()
        .map(|event| match *event {
            Event::MonopolyCardsTaken { count, .. } => count,
            _ => 0,
        })
        .sum()
}

/// The left edge of a resource row centred in the dialog.
fn row_left() -> f32 {
    (WIDTH - ResourceRow::width(ROW_CARD_WIDTH)) * 0.5
}

/// The top of the line under the resource row.
fn below_row() -> f32 {
    ROW_TOP + ResourceRow::height(ROW_CARD_WIDTH) + 16.0
}

fn year_of_plenty_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    picked: ResourceCounts,
) -> UiNodeHandle {
    let counter_top = below_row();
    let buttons = counter_top + 38.0;
    let height = buttons + BUTTON_HEIGHT + 24.0;
    let mut screen = Screen::centered(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    dialog_title(&mut screen, state, state.active_player(), "Year of plenty");
    let count = state.year_of_plenty_count();
    let note =
        format!("Click {count} cards to take from the bank, the same one twice if you like.");
    screen.text([25.0, 66.0, WIDTH - 50.0, 24.0], note, NOTE);
    let takes = |resource| can_pick(state, picked, resource);
    let row = RowCards {
        counts: Some(picked),
        takes: &takes,
    };
    let at = UiPoint::new(row_left(), ROW_TOP);
    screen.resource_row(PLENTY_ROW, at, ROW_CARD_WIDTH, row);
    let complete = picked.total() == count;
    screen.text(
        [25.0, counter_top, WIDTH - 50.0, 24.0],
        format!("Picked {} of {count}", picked.total()),
        STATUS.coloured(if complete { GOLD } else { MUTED }),
    );
    back_button(&mut screen, buttons);
    let clear = (picked.total() > 0).then(|| DialogButton::Clear.id());
    let middle = (WIDTH - BUTTON_WIDTH) * 0.5;
    let clear_rect = [middle, buttons, BUTTON_WIDTH, BUTTON_HEIGHT];
    screen.button(clear_rect, "Clear", clear.as_deref(), false);
    let action = Action::play_year_of_plenty(state.active_player(), picked);
    let take = state.check(&action).is_ok();
    let id = take.then(|| DialogButton::Take.id());
    let take_rect = [
        WIDTH - 25.0 - BUTTON_WIDTH,
        buttons,
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    ];
    screen.button(take_rect, "Take cards", id.as_deref(), take);
    screen.root
}

fn monopoly_view(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let buttons = below_row();
    let height = buttons + BUTTON_HEIGHT + 24.0;
    let mut screen = Screen::centered(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    dialog_title(&mut screen, state, state.active_player(), "Monopoly");
    screen.text(
        [25.0, 66.0, WIDTH - 50.0, 24.0],
        "Click a resource: every other player gives you all of theirs.",
        NOTE,
    );
    let takes = |_| true;
    let row = RowCards {
        counts: None,
        takes: &takes,
    };
    let at = UiPoint::new(row_left(), ROW_TOP);
    screen.resource_row(MONOPOLY_ROW, at, ROW_CARD_WIDTH, row);
    back_button(&mut screen, buttons);
    screen.root
}

fn monopoly_taken_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    resource: Resource,
    count: u32,
) -> UiNodeHandle {
    let height = 190.0;
    let mut screen = Screen::centered(ui, viewport, WIDTH, height);
    screen.frame(WIDTH, height);
    dialog_title(&mut screen, state, state.active_player(), "Monopoly");
    let cards = if count == 1 { "card" } else { "cards" };
    screen.text(
        [25.0, 70.0, WIDTH - 50.0, 26.0],
        format!(
            "Took {count} {} {cards} from the other players.",
            resource_name(resource).to_lowercase()
        ),
        LABEL,
    );
    screen.button(
        [25.0, height - 62.0, WIDTH - 50.0, BUTTON_HEIGHT],
        "Done",
        Some(&DialogButton::Close.id()),
        true,
    );
    screen.root
}

/// Leaves the dialog, keeping the card in the hand.
fn back_button(screen: &mut Screen<'_>, y: f32) {
    screen.button(
        [25.0, y, BUTTON_WIDTH, BUTTON_HEIGHT],
        "Back",
        Some(&DialogButton::Back.id()),
        false,
    );
}

#[cfg(test)]
mod tests;
