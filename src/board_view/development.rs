//! The active player's development cards on one shared screen.
//!
//! The dialog shows the active player's own cards, buys new ones and plays one a turn.
//! A knight hands over to the robber move and road building to free road placement on the
//! board, which the turn panel and `pieces` already handle; year of plenty and monopoly
//! open a picker first. Every purchase and play goes
//! through [`GameState::apply`], so the dialog allows only what the rules accept. Other
//! players only ever see a card count, on the scoreboard.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiColor, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::DEVELOPMENT_COST;
use crate::rules::{
    Action, DevelopmentCard, Event, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts,
};

use super::screens::{colour_swatch, Screen, GOLD, INK, MUTED, PANEL};

/// The turn panel's Cards button, which opens the dialog before or after rolling.
pub(super) const DEVELOPMENT_OPEN: &str = "catan-development-open";

/// The order cards are shown in.
const CARDS: [DevelopmentCard; 5] = [
    DevelopmentCard::Knight,
    DevelopmentCard::RoadBuilding,
    DevelopmentCard::YearOfPlenty,
    DevelopmentCard::Monopoly,
    DevelopmentCard::VictoryPoint,
];

const CARD_WIDTH: f32 = 120.0;
const CARD_HEIGHT: f32 = 150.0;
const CARD_GAP: f32 = 14.0;
const CARDS_TOP: f32 = 84.0;
const HAND_WIDTH: f32 = 2.0 * 25.0 + 5.0 * CARD_WIDTH + 4.0 * CARD_GAP;
const HAND_HEIGHT: f32 = 400.0;
const PICKER_WIDTH: f32 = 560.0;
const ROW_TOP: f32 = 120.0;
const ROW_HEIGHT: f32 = 42.0;
const CARD_FRAME: UiColor = UiColor::rgba(240, 229, 196, 255);
const CARD_INK: UiColor = UiColor::rgba(41, 32, 18, 255);

/// The development cards dialog, opened for the turn it was opened on.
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
    /// The active player's cards, with buy and play buttons.
    Hand,
    /// The player picks the cards year of plenty takes from the bank.
    YearOfPlenty { picked: ResourceCounts },
    /// The player names the resource monopoly takes.
    Monopoly,
    /// Monopoly took `count` cards of `resource` from the other players.
    MonopolyTaken { resource: Resource, count: u32 },
}

/// A button press in the cards dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DevelopmentClick {
    Open,
    Close,
    Buy,
    Play(DevelopmentCard),
    /// One more card of the resource for year of plenty, or the resource for monopoly.
    Pick(Resource),
    /// One fewer card of the resource for year of plenty.
    Unpick(Resource),
    /// Takes the picked year of plenty cards.
    Take,
    /// Leaves a picker for the hand without playing the card.
    Back,
}

impl DevelopmentClick {
    fn id(self) -> String {
        match self {
            Self::Open => DEVELOPMENT_OPEN.to_owned(),
            Self::Close => "catan-development-close".to_owned(),
            Self::Buy => "catan-development-buy".to_owned(),
            Self::Play(card) => format!("catan-development-play-{card:?}"),
            Self::Pick(resource) => format!("catan-development-pick-{resource:?}"),
            Self::Unpick(resource) => format!("catan-development-unpick-{resource:?}"),
            Self::Take => "catan-development-take".to_owned(),
            Self::Back => "catan-development-back".to_owned(),
        }
    }

    /// Every click the dialog can produce.
    fn all() -> impl Iterator<Item = DevelopmentClick> {
        let fixed = [Self::Open, Self::Close, Self::Buy, Self::Take, Self::Back];
        let plays = CARDS.into_iter().map(Self::Play);
        let picks = Resource::ALL
            .into_iter()
            .flat_map(|resource| [Self::Pick(resource), Self::Unpick(resource)]);
        fixed.into_iter().chain(plays).chain(picks)
    }
}

/// How many of one kind of card the player holds, split by whether they may play them yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldKind {
    card: DevelopmentCard,
    /// Bought on an earlier turn.
    ready: u32,
    /// Bought this turn, so not playable until the next.
    new: u32,
}

impl HeldKind {
    /// The kinds of card `player` holds, in [`CARDS`] order.
    fn of(state: &GameState, player: PlayerId) -> Vec<HeldKind> {
        CARDS
            .into_iter()
            .map(|card| {
                let held = state
                    .development_cards(player)
                    .iter()
                    .filter(|h| h.card == card);
                let new = held
                    .clone()
                    .filter(|h| h.bought_on_turn == state.turn_number())
                    .count() as u32;
                HeldKind {
                    card,
                    ready: held.count() as u32 - new,
                    new,
                }
            })
            .filter(|kind| kind.ready + kind.new > 0)
            .collect()
    }
}

impl DevelopmentDialog {
    /// Whether the dialog covers the screen, so other dialogs and board clicks wait.
    pub(super) fn is_open(&self) -> bool {
        self.view != DialogView::Closed
    }

    /// Applies the cards button clicked this frame, if any.
    pub(super) fn update(&mut self, state: &mut GameState, input: &Input) {
        if let Some(click) = DevelopmentClick::all().find(|click| input.hud_clicked(&click.id())) {
            self.handle(state, click);
        }
    }

    fn handle(&mut self, state: &mut GameState, click: DevelopmentClick) {
        self.follow(state);
        self.view = match (self.view, click) {
            (DialogView::Closed, DevelopmentClick::Open) if can_open(state) => {
                self.opened_on_turn = state.turn_number();
                DialogView::Hand
            }
            (DialogView::Hand, DevelopmentClick::Buy) => {
                apply(state, &Action::buy_development_card(state.active_player()));
                DialogView::Hand
            }
            (DialogView::Hand, DevelopmentClick::Play(card)) => play(state, card),
            (DialogView::YearOfPlenty { picked }, DevelopmentClick::Pick(resource)) => {
                DialogView::YearOfPlenty {
                    picked: pick_more(state, picked, resource),
                }
            }
            (DialogView::YearOfPlenty { mut picked }, DevelopmentClick::Unpick(resource)) => {
                picked.remove(resource, picked.get(resource).min(1));
                DialogView::YearOfPlenty { picked }
            }
            (DialogView::YearOfPlenty { picked }, DevelopmentClick::Take) => {
                let action = Action::play_year_of_plenty(state.active_player(), picked);
                match apply(state, &action) {
                    Some(_) => DialogView::Closed,
                    None => self.view,
                }
            }
            (DialogView::Monopoly, DevelopmentClick::Pick(resource)) => monopoly(state, resource),
            (DialogView::YearOfPlenty { .. } | DialogView::Monopoly, DevelopmentClick::Back) => {
                DialogView::Hand
            }
            (_, DevelopmentClick::Close) => DialogView::Closed,
            (view, _) => view,
        };
    }

    /// Closes the dialog once its turn is over or the game left the phases cards are
    /// played in, so it never shows one player's cards to the next.
    fn follow(&mut self, state: &GameState) {
        if !can_open(state) || state.turn_number() != self.opened_on_turn {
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
            DialogView::Hand => Some(hand_view(ui, viewport, state)),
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

/// Cards are bought and played before or after rolling.
fn can_open(state: &GameState) -> bool {
    matches!(state.phase(), Phase::Roll | Phase::Main)
}

/// Applies `action`, returning its events, or `None` when the rules refuse it.
fn apply(state: &mut GameState, action: &Action) -> Option<Vec<Event>> {
    state.apply(action).ok()
}

/// Plays `card`, or opens its picker. A knight continues in the robber flow and road
/// building on the board, so the dialog closes for both.
fn play(state: &mut GameState, card: DevelopmentCard) -> DialogView {
    let player = state.active_player();
    if !state.playable_development_cards().contains(&card) {
        return DialogView::Hand;
    }
    match card {
        DevelopmentCard::Knight => {
            apply(state, &Action::play_knight(player));
            DialogView::Closed
        }
        DevelopmentCard::RoadBuilding => {
            apply(state, &Action::play_road_building(player));
            DialogView::Closed
        }
        DevelopmentCard::YearOfPlenty => DialogView::YearOfPlenty {
            picked: ResourceCounts::default(),
        },
        DevelopmentCard::Monopoly => DialogView::Monopoly,
        DevelopmentCard::VictoryPoint => DialogView::Hand,
    }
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

fn monopoly(state: &mut GameState, resource: Resource) -> DialogView {
    let action = Action::play_monopoly(state.active_player(), resource);
    let Some(events) = apply(state, &action) else {
        return DialogView::Monopoly;
    };
    let count = events
        .iter()
        .map(|event| match *event {
            Event::MonopolyCardsTaken { count, .. } => count,
            _ => 0,
        })
        .sum();
    DialogView::MonopolyTaken { resource, count }
}

fn hand_view(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let player = state.active_player();
    let mut screen = Screen::centered(ui, viewport, HAND_WIDTH, HAND_HEIGHT);
    screen.panel([0.0, 0.0, HAND_WIDTH, HAND_HEIGHT], PANEL, 18.0);
    title(
        &mut screen,
        state,
        &format!("{} · development cards", player_label(player)),
    );
    screen.text(
        [25.0, 54.0, HAND_WIDTH - 50.0, 22.0],
        "Only the player whose turn it is should look.",
        14.0,
        MUTED,
    );
    let held = HeldKind::of(state, player);
    if held.is_empty() {
        screen.text(
            [25.0, CARDS_TOP + 56.0, HAND_WIDTH - 50.0, 26.0],
            "No development cards yet.",
            17.0,
            MUTED,
        );
    }
    let playable = state.playable_development_cards();
    for (slot, kind) in held.into_iter().enumerate() {
        let at = UiPoint::new(25.0 + (CARD_WIDTH + CARD_GAP) * slot as f32, CARDS_TOP);
        card(&mut screen, at, kind);
        play_control(&mut screen, state, at, kind, playable.contains(&kind.card));
    }
    buy_row(&mut screen, state);
    screen.button(
        [HAND_WIDTH - 205.0, HAND_HEIGHT - 62.0, 180.0, 42.0],
        "Close",
        Some(&DevelopmentClick::Close.id()),
        false,
    );
    screen.root
}

/// One card of `kind.card`, with how many are held and how many are new.
fn card(screen: &mut Screen<'_>, at: UiPoint, kind: HeldKind) {
    screen.panel([at.x, at.y, CARD_WIDTH, CARD_HEIGHT], CARD_FRAME, 8.0);
    screen.panel(
        [at.x + 6.0, at.y + 6.0, CARD_WIDTH - 12.0, 86.0],
        card_colour(kind.card),
        5.0,
    );
    screen.text(
        [at.x + 12.0, at.y + 24.0, CARD_WIDTH - 24.0, 44.0],
        format!("x{}", kind.ready + kind.new),
        32.0,
        CARD_INK,
    );
    screen.text(
        [at.x + 8.0, at.y + 98.0, CARD_WIDTH - 16.0, 22.0],
        card_name(kind.card),
        14.0,
        CARD_INK,
    );
    if kind.new > 0 {
        screen.text(
            [at.x + 8.0, at.y + 122.0, CARD_WIDTH - 16.0, 20.0],
            format!("{} new", kind.new),
            13.0,
            CARD_INK.with_alpha(0.7),
        );
    }
}

/// The Play button under a card, or why it cannot be played now.
fn play_control(
    screen: &mut Screen<'_>,
    state: &GameState,
    at: UiPoint,
    kind: HeldKind,
    playable: bool,
) {
    let below = [at.x, at.y + CARD_HEIGHT + 10.0, CARD_WIDTH, 38.0];
    if playable {
        let id = DevelopmentClick::Play(kind.card).id();
        screen.button(below, "Play", Some(&id), true);
        return;
    }
    let note = play_note(state, kind);
    screen.text(
        [below[0], below[1] + 8.0, below[2], 22.0],
        note,
        13.0,
        MUTED,
    );
}

/// Why a held card the rules refuse cannot be played now.
fn play_note(state: &GameState, kind: HeldKind) -> &'static str {
    let Some(probe) = probe_action(state, kind.card) else {
        return "Counts at the end";
    };
    if kind.ready == 0 {
        return "Playable next turn";
    }
    match state.check(&probe) {
        Err(Rejection::DevelopmentCardAlreadyPlayed) => "One card a turn",
        Err(Rejection::WrongYearOfPlentyCount { .. } | Rejection::BankOut { .. }) => {
            "The bank is empty"
        }
        _ => "Not playable now",
    }
}

/// A play of `card` whose rejection says why the card cannot be played now, or `None` for
/// a victory point, which is never played. Year of plenty names no cards, so the rules
/// check its timing first and the bank after.
fn probe_action(state: &GameState, card: DevelopmentCard) -> Option<Action> {
    let player = state.active_player();
    Some(match card {
        DevelopmentCard::Knight => Action::play_knight(player),
        DevelopmentCard::RoadBuilding => Action::play_road_building(player),
        DevelopmentCard::YearOfPlenty => {
            Action::play_year_of_plenty(player, ResourceCounts::default())
        }
        DevelopmentCard::Monopoly => Action::play_monopoly(player, Resource::Brick),
        DevelopmentCard::VictoryPoint => return None,
    })
}

/// The deck count, the cost and the Buy button, enabled only when the rules accept a
/// purchase.
fn buy_row(screen: &mut Screen<'_>, state: &GameState) {
    let y = HAND_HEIGHT - 62.0;
    let buy = state.check(&Action::buy_development_card(state.active_player()));
    screen.text(
        [25.0, y - 34.0, 420.0, 24.0],
        format!(
            "{} left in the deck · costs {}",
            state.development_cards_remaining(),
            cost_label(&DEVELOPMENT_COST)
        ),
        15.0,
        MUTED,
    );
    let id = buy.is_ok().then(|| DevelopmentClick::Buy.id());
    screen.button([25.0, y, 180.0, 42.0], "Buy a card", id.as_deref(), false);
    if let Err(rejection) = buy {
        screen.text(
            [220.0, y + 10.0, 300.0, 24.0],
            buy_refusal(rejection),
            15.0,
            MUTED,
        );
    }
}

fn buy_refusal(rejection: Rejection) -> &'static str {
    match rejection {
        Rejection::DevelopmentDeckEmpty => "The deck is empty.",
        Rejection::CannotAfford { .. } => "Not enough cards to buy one.",
        Rejection::WrongPhase { phase: Phase::Roll } => "Roll the dice before buying.",
        _ => "Buying is not allowed now.",
    }
}

fn year_of_plenty_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    picked: ResourceCounts,
) -> UiNodeHandle {
    let height = ROW_TOP + ROW_HEIGHT * 5.0 + 110.0;
    let mut screen = Screen::centered(ui, viewport, PICKER_WIDTH, height);
    screen.panel([0.0, 0.0, PICKER_WIDTH, height], PANEL, 18.0);
    title(&mut screen, state, "Year of plenty");
    let count = state.year_of_plenty_count();
    screen.text(
        [25.0, 60.0, 510.0, 24.0],
        format!("Take {count} cards from the bank."),
        16.0,
        MUTED,
    );
    screen.text([25.0, 92.0, 120.0, 22.0], "Resource", 14.0, MUTED);
    screen.text([180.0, 92.0, 120.0, 22.0], "Take", 14.0, MUTED);
    screen.text([400.0, 92.0, 120.0, 22.0], "In the bank", 14.0, MUTED);
    for (row, resource) in Resource::ALL.into_iter().enumerate() {
        let y = ROW_TOP + ROW_HEIGHT * row as f32;
        screen.text(
            [25.0, y + 8.0, 140.0, 24.0],
            resource_name(resource),
            16.0,
            INK,
        );
        stepper(&mut screen, state, UiPoint::new(180.0, y), picked, resource);
        number(
            &mut screen,
            UiPoint::new(420.0, y),
            state.bank().get(resource),
        );
    }
    let footer = ROW_TOP + ROW_HEIGHT * 5.0;
    screen.text(
        [25.0, footer + 6.0, 510.0, 24.0],
        format!("Picked {} of {count}.", picked.total()),
        15.0,
        if picked.total() == count { GOLD } else { MUTED },
    );
    let buttons = footer + 44.0;
    back_button(&mut screen, buttons);
    let take = state
        .check(&Action::play_year_of_plenty(state.active_player(), picked))
        .is_ok();
    let id = take.then(|| DevelopmentClick::Take.id());
    screen.button(
        [PICKER_WIDTH - 205.0, buttons, 180.0, 42.0],
        "Take cards",
        id.as_deref(),
        take,
    );
    screen.root
}

fn stepper(
    screen: &mut Screen<'_>,
    state: &GameState,
    at: UiPoint,
    picked: ResourceCounts,
    resource: Resource,
) {
    let held = picked.get(resource);
    let fewer = (held > 0).then(|| DevelopmentClick::Unpick(resource).id());
    let more = can_pick(state, picked, resource).then(|| DevelopmentClick::Pick(resource).id());
    screen.button([at.x, at.y, 34.0, 34.0], "-", fewer.as_deref(), false);
    number(screen, UiPoint::new(at.x + 46.0, at.y), held);
    screen.button([at.x + 82.0, at.y, 34.0, 34.0], "+", more.as_deref(), false);
}

fn monopoly_view(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let height = 250.0;
    let mut screen = Screen::centered(ui, viewport, PICKER_WIDTH, height);
    screen.panel([0.0, 0.0, PICKER_WIDTH, height], PANEL, 18.0);
    title(&mut screen, state, "Monopoly");
    screen.text(
        [25.0, 60.0, 510.0, 24.0],
        "Name a resource: every other player gives you all of theirs.",
        16.0,
        MUTED,
    );
    for (slot, resource) in Resource::ALL.into_iter().enumerate() {
        let id = DevelopmentClick::Pick(resource).id();
        screen.button(
            [25.0 + 104.0 * slot as f32, 104.0, 94.0, 48.0],
            resource_name(resource),
            Some(&id),
            false,
        );
    }
    back_button(&mut screen, height - 62.0);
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
    let mut screen = Screen::centered(ui, viewport, PICKER_WIDTH, height);
    screen.panel([0.0, 0.0, PICKER_WIDTH, height], PANEL, 18.0);
    title(&mut screen, state, "Monopoly");
    let cards = if count == 1 { "card" } else { "cards" };
    screen.text(
        [25.0, 70.0, 510.0, 26.0],
        format!(
            "Took {count} {} {cards} from the other players.",
            resource_name(resource).to_lowercase()
        ),
        17.0,
        INK,
    );
    screen.button(
        [25.0, height - 62.0, 510.0, 42.0],
        "Done",
        Some(&DevelopmentClick::Close.id()),
        true,
    );
    screen.root
}

/// Leaves a picker for the hand, keeping the card.
fn back_button(screen: &mut Screen<'_>, y: f32) {
    screen.button(
        [25.0, y, 180.0, 42.0],
        "Back",
        Some(&DevelopmentClick::Back.id()),
        false,
    );
}

fn title(screen: &mut Screen<'_>, state: &GameState, text: &str) {
    let colour = state.player(state.active_player()).colour;
    screen.panel([25.0, 26.0, 18.0, 18.0], colour_swatch(colour), 4.0);
    screen.text([55.0, 16.0, 600.0, 38.0], text, 24.0, INK);
}

fn number(screen: &mut Screen<'_>, at: UiPoint, value: u32) {
    screen.text([at.x, at.y + 7.0, 40.0, 24.0], value.to_string(), 17.0, INK);
}

fn cost_label(cost: &ResourceCounts) -> String {
    Resource::ALL
        .into_iter()
        .filter(|&resource| cost.get(resource) > 0)
        .map(|resource| {
            format!(
                "{} {}",
                cost.get(resource),
                resource_name(resource).to_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn card_name(card: DevelopmentCard) -> &'static str {
    match card {
        DevelopmentCard::Knight => "Knight",
        DevelopmentCard::VictoryPoint => "Victory point",
        DevelopmentCard::RoadBuilding => "Road building",
        DevelopmentCard::YearOfPlenty => "Year of plenty",
        DevelopmentCard::Monopoly => "Monopoly",
    }
}

/// The card face. The HUD cannot draw textures yet, so the knight art is a colour field
/// like the placeholder cards.
fn card_colour(card: DevelopmentCard) -> UiColor {
    match card {
        DevelopmentCard::Knight => UiColor::rgba(196, 92, 80, 255),
        DevelopmentCard::VictoryPoint => UiColor::rgba(236, 190, 84, 255),
        DevelopmentCard::RoadBuilding => UiColor::rgba(178, 128, 86, 255),
        DevelopmentCard::YearOfPlenty => UiColor::rgba(140, 196, 106, 255),
        DevelopmentCard::Monopoly => UiColor::rgba(160, 128, 206, 255),
    }
}

fn player_label(player: PlayerId) -> String {
    format!("Player {}", player.index() + 1)
}

fn resource_name(resource: Resource) -> &'static str {
    match resource {
        Resource::Wood => "Wood",
        Resource::Wheat => "Wheat",
        Resource::Sheep => "Sheep",
        Resource::Brick => "Brick",
        Resource::Stone => "Stone",
    }
}

#[cfg(test)]
mod tests;
