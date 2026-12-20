//! Trade dialogs between two players on one shared screen.
//!
//! The active player builds an offer and picks who receives it. The screen then asks to be
//! handed to the recipient, who sees the offer next to their own hand and accepts or
//! declines, and finally asks to be handed back. Every offer and answer goes through
//! [`GameState::apply`], so the dialog allows only what the rules accept.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::BANK_PER_RESOURCE;
use crate::rules::{
    Action, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts, TradeOffer,
};

use super::screens::{colour_name, colour_swatch, Screen, GOLD, INK, MUTED, PANEL};

/// Opens the offer dialog during the main phase. Temporary: the turn HUD should host this
/// button, or send [`TradeClick::Open`] from its own.
pub(super) const TRADE_OPEN: &str = "catan-trade-open";

const OFFER_WIDTH: f32 = 600.0;
const ROW_TOP: f32 = 156.0;
const ROW_HEIGHT: f32 = 42.0;

/// Where the trade dialog is. The open offer itself lives in the rules'
/// [`Phase::TradeResponse`]; this only tracks who the screen is shown to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum TradeDialog {
    #[default]
    Closed,
    /// The active player is building an offer.
    Building(OfferDraft),
    /// The offer is open and the screen waits to be handed to the recipient.
    PassToRecipient,
    /// The recipient sees the offer and their own hand.
    Responding,
    /// The recipient answered and the screen waits to be handed back to the proposer.
    PassBack { offer: TradeOffer, accepted: bool },
}

/// An offer the active player is still editing, from the proposer's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OfferDraft {
    recipient: PlayerId,
    give: ResourceCounts,
    want: ResourceCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Give,
    Want,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    More,
    Fewer,
}

/// A button press in the trade dialogs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TradeClick {
    Open,
    Cancel,
    Recipient(PlayerId),
    Adjust {
        side: Side,
        resource: Resource,
        step: Step,
    },
    Send,
    Reveal,
    Accept,
    Decline,
    Continue,
}

impl TradeClick {
    fn id(self) -> String {
        match self {
            Self::Open => TRADE_OPEN.to_owned(),
            Self::Cancel => "catan-trade-cancel".to_owned(),
            Self::Recipient(player) => format!("catan-trade-recipient-{}", player.0),
            Self::Adjust {
                side,
                resource,
                step,
            } => format!("catan-trade-{side:?}-{resource:?}-{step:?}"),
            Self::Send => "catan-trade-send".to_owned(),
            Self::Reveal => "catan-trade-reveal".to_owned(),
            Self::Accept => "catan-trade-accept".to_owned(),
            Self::Decline => "catan-trade-decline".to_owned(),
            Self::Continue => "catan-trade-continue".to_owned(),
        }
    }

    /// Every click the dialogs can produce in a game of `players` players.
    fn all(players: usize) -> impl Iterator<Item = TradeClick> {
        let fixed = [
            Self::Open,
            Self::Cancel,
            Self::Send,
            Self::Reveal,
            Self::Accept,
            Self::Decline,
            Self::Continue,
        ];
        let recipients = (0..players).map(|seat| Self::Recipient(PlayerId::from_index(seat)));
        let adjustments = [Side::Give, Side::Want].into_iter().flat_map(|side| {
            Resource::ALL.into_iter().flat_map(move |resource| {
                [Step::More, Step::Fewer].map(|step| Self::Adjust {
                    side,
                    resource,
                    step,
                })
            })
        });
        fixed.into_iter().chain(recipients).chain(adjustments)
    }
}

impl OfferDraft {
    fn new(state: &GameState) -> Self {
        let active = state.active_player();
        Self {
            recipient: PlayerId::from_index((active.index() + 1) % state.players().len()),
            give: ResourceCounts::default(),
            want: ResourceCounts::default(),
        }
    }

    fn side(&self, side: Side) -> &ResourceCounts {
        match side {
            Side::Give => &self.give,
            Side::Want => &self.want,
        }
    }

    fn side_mut(&mut self, side: Side) -> &mut ResourceCounts {
        match side {
            Side::Give => &mut self.give,
            Side::Want => &mut self.want,
        }
    }

    /// Whether one more `resource` fits on `side`: the proposer holds it to give, and the
    /// other side does not name it.
    fn can_add(&self, state: &GameState, side: Side, resource: Resource) -> bool {
        let other = match side {
            Side::Give => Side::Want,
            Side::Want => Side::Give,
        };
        let limit = match side {
            Side::Give => state.player(state.active_player()).hand.get(resource),
            Side::Want => BANK_PER_RESOURCE,
        };
        self.side(other).get(resource) == 0 && self.side(side).get(resource) < limit
    }

    fn adjust(&mut self, state: &GameState, side: Side, resource: Resource, step: Step) {
        match step {
            Step::More if self.can_add(state, side, resource) => {
                self.side_mut(side).add(resource, 1)
            }
            Step::Fewer if self.side(side).get(resource) > 0 => {
                self.side_mut(side).remove(resource, 1)
            }
            Step::More | Step::Fewer => {}
        }
    }

    fn check(&self, state: &GameState) -> Result<(), Rejection> {
        state.check_offer(self.recipient, self.give, self.want)
    }

    fn action(&self, state: &GameState) -> Action {
        Action::offer_trade(state.active_player(), self.recipient, self.give, self.want)
    }
}

impl TradeDialog {
    /// Applies the trade button clicked this frame, if any.
    pub(super) fn update(&mut self, state: &mut GameState, input: &Input) {
        if let Some(click) =
            TradeClick::all(state.players().len()).find(|click| input.hud_clicked(&click.id()))
        {
            self.handle(state, click);
        }
    }

    fn handle(&mut self, state: &mut GameState, click: TradeClick) {
        self.follow(state);
        *self = match (*self, click) {
            (Self::Closed, TradeClick::Open) if state.phase() == Phase::Main => {
                Self::Building(OfferDraft::new(state))
            }
            (Self::Building(_), TradeClick::Cancel) => Self::Closed,
            (Self::Building(draft), TradeClick::Recipient(recipient))
                if recipient != state.active_player() =>
            {
                Self::Building(OfferDraft { recipient, ..draft })
            }
            (
                Self::Building(mut draft),
                TradeClick::Adjust {
                    side,
                    resource,
                    step,
                },
            ) => {
                draft.adjust(state, side, resource, step);
                Self::Building(draft)
            }
            (Self::Building(draft), TradeClick::Send) => match state.apply(&draft.action(state)) {
                Ok(_) => Self::PassToRecipient,
                Err(_) => *self,
            },
            (Self::PassToRecipient, TradeClick::Reveal) => Self::Responding,
            (Self::Responding, TradeClick::Accept) => self.answer(state, true),
            (Self::Responding, TradeClick::Decline) => self.answer(state, false),
            (Self::PassBack { .. }, TradeClick::Continue) => Self::Closed,
            (dialog, _) => dialog,
        };
    }

    fn answer(&self, state: &mut GameState, accepted: bool) -> Self {
        let Some(offer) = state.pending_trade() else {
            return Self::Closed;
        };
        let action = if accepted {
            Action::accept_trade(offer.recipient)
        } else {
            Action::decline_trade(offer.recipient)
        };
        match state.apply(&action) {
            Ok(_) => Self::PassBack { offer, accepted },
            Err(_) => *self,
        }
    }

    /// Keeps the dialog in step with an offer opened or closed outside it.
    fn follow(&mut self, state: &GameState) {
        let responding = matches!(self, Self::PassToRecipient | Self::Responding);
        match (state.pending_trade().is_some(), responding) {
            (true, false) => *self = Self::PassToRecipient,
            (false, true) => *self = Self::Closed,
            _ => {}
        }
    }

    /// The only hand the dialog shows: the proposer's while building, the recipient's while
    /// responding, and none while the screen changes hands.
    fn shown_hand(&self, state: &GameState) -> Option<PlayerId> {
        match self {
            Self::Building(_) => Some(state.active_player()),
            Self::Responding => state.pending_trade().map(|offer| offer.recipient),
            Self::Closed | Self::PassToRecipient | Self::PassBack { .. } => None,
        }
    }

    pub(super) fn hud(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> Option<UiNodeHandle> {
        let mut dialog = *self;
        dialog.follow(state);
        match dialog {
            Self::Closed => (state.phase() == Phase::Main).then(|| open_button(ui, viewport)),
            Self::Building(draft) => Some(offer_view(ui, viewport, state, &draft)),
            Self::PassToRecipient => state.pending_trade().map(|offer| {
                let note = format!("{} offers a trade.", player_label(offer.proposer));
                handover(
                    ui,
                    viewport,
                    state,
                    offer.recipient,
                    &note,
                    TradeClick::Reveal,
                )
            }),
            Self::Responding => {
                let recipient = dialog.shown_hand(state)?;
                state
                    .pending_trade()
                    .map(|offer| response_view(ui, viewport, state, &offer, recipient))
            }
            Self::PassBack { offer, accepted } => {
                let verb = if accepted { "accepted" } else { "declined" };
                let note = format!("{} {verb} the trade.", player_label(offer.recipient));
                Some(handover(
                    ui,
                    viewport,
                    state,
                    offer.proposer,
                    &note,
                    TradeClick::Continue,
                ))
            }
        }
    }
}

/// Temporary: a lone Trade button in the bottom-right corner until the turn HUD hosts it.
fn open_button(ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
    let scale = 1.0_f32
        .min(viewport.width() / 480.0)
        .min(viewport.height() / 340.0);
    let origin = (
        viewport.width() - 154.0 * scale,
        viewport.height() - 56.0 * scale,
    );
    let mut screen = Screen::new(ui, viewport, origin, scale);
    screen.button(
        [0.0, 0.0, 140.0, 42.0],
        "Trade",
        Some(&TradeClick::Open.id()),
        false,
    );
    screen.root
}

fn offer_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    draft: &OfferDraft,
) -> UiNodeHandle {
    let proposer = state.active_player();
    let height = ROW_TOP + ROW_HEIGHT * 5.0 + 110.0;
    let mut screen = Screen::centered(ui, viewport, OFFER_WIDTH, height);
    screen.panel([0.0, 0.0, OFFER_WIDTH, height], PANEL, 18.0);
    title(
        &mut screen,
        state,
        proposer,
        &format!("{} offers a trade", player_label(proposer)),
    );
    recipient_buttons(&mut screen, state, draft);
    headers(&mut screen, "You give", "You want");
    let hand = state.player(proposer).hand;
    for (row, resource) in Resource::ALL.into_iter().enumerate() {
        let y = ROW_TOP + ROW_HEIGHT * row as f32;
        screen.text(
            [25.0, y + 8.0, 120.0, 24.0],
            resource_name(resource),
            16.0,
            INK,
        );
        for (x, side) in [(160.0, Side::Give), (320.0, Side::Want)] {
            stepper(
                &mut screen,
                state,
                draft,
                UiPoint::new(x, y),
                side,
                resource,
            );
        }
        count(&mut screen, UiPoint::new(500.0, y), hand.get(resource));
    }
    let status = draft.check(state);
    let footer = ROW_TOP + ROW_HEIGHT * 5.0;
    let message = match status {
        Ok(()) => format!("{} sees the offer next.", player_label(draft.recipient)),
        Err(rejection) => rejection_message(rejection, proposer),
    };
    let colour = if status.is_ok() { GOLD } else { MUTED };
    screen.text([25.0, footer + 6.0, 550.0, 24.0], message, 15.0, colour);
    let send = status.is_ok().then(|| TradeClick::Send.id());
    let buttons = footer + 44.0;
    screen.button(
        [25.0, buttons, 180.0, 42.0],
        "Cancel",
        Some(&TradeClick::Cancel.id()),
        false,
    );
    screen.button(
        [395.0, buttons, 180.0, 42.0],
        "Offer",
        send.as_deref(),
        status.is_ok(),
    );
    screen.root
}

fn response_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    offer: &TradeOffer,
    recipient: PlayerId,
) -> UiNodeHandle {
    let height = ROW_TOP + ROW_HEIGHT * 5.0 + 110.0;
    let mut screen = Screen::centered(ui, viewport, OFFER_WIDTH, height);
    screen.panel([0.0, 0.0, OFFER_WIDTH, height], PANEL, 18.0);
    title(
        &mut screen,
        state,
        offer.proposer,
        &format!("{} offers you a trade", player_label(offer.proposer)),
    );
    screen.text(
        [25.0, 76.0, 550.0, 26.0],
        format!("Showing the hand of {}", player_label(recipient)),
        16.0,
        MUTED,
    );
    headers(&mut screen, "You get", "You give");
    let hand = state.player(recipient).hand;
    for (row, resource) in Resource::ALL.into_iter().enumerate() {
        let y = ROW_TOP + ROW_HEIGHT * row as f32;
        screen.text(
            [25.0, y + 8.0, 120.0, 24.0],
            resource_name(resource),
            16.0,
            INK,
        );
        count(
            &mut screen,
            UiPoint::new(200.0, y),
            offer.give.get(resource),
        );
        count(
            &mut screen,
            UiPoint::new(360.0, y),
            offer.want.get(resource),
        );
        count(&mut screen, UiPoint::new(500.0, y), hand.get(resource));
    }
    let footer = ROW_TOP + ROW_HEIGHT * 5.0;
    let accept = state.check_accept();
    if let Err(rejection) = accept {
        let message = rejection_message(rejection, offer.proposer);
        screen.text([25.0, footer + 6.0, 550.0, 24.0], message, 15.0, MUTED);
    }
    let buttons = footer + 44.0;
    screen.button(
        [25.0, buttons, 180.0, 42.0],
        "Decline",
        Some(&TradeClick::Decline.id()),
        false,
    );
    let accept_id = accept.is_ok().then(|| TradeClick::Accept.id());
    screen.button(
        [395.0, buttons, 180.0, 42.0],
        "Accept",
        accept_id.as_deref(),
        accept.is_ok(),
    );
    screen.root
}

/// A screen that hides every hand until `player` takes the screen.
fn handover(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    note: &str,
    click: TradeClick,
) -> UiNodeHandle {
    let mut screen = Screen::centered(ui, viewport, 460.0, 196.0);
    screen.panel([0.0, 0.0, 460.0, 196.0], PANEL, 18.0);
    title(
        &mut screen,
        state,
        player,
        &format!("Pass the screen to {}", player_label(player)),
    );
    screen.text([25.0, 76.0, 410.0, 26.0], note, 16.0, MUTED);
    screen.button(
        [25.0, 128.0, 410.0, 42.0],
        &format!("I am {}", player_label(player)),
        Some(&click.id()),
        true,
    );
    screen.root
}

fn title(screen: &mut Screen<'_>, state: &GameState, player: PlayerId, text: &str) {
    let colour = state.player(player).colour;
    screen.panel([25.0, 32.0, 18.0, 18.0], colour_swatch(colour), 4.0);
    screen.text([55.0, 22.0, 520.0, 38.0], text, 24.0, INK);
}

fn recipient_buttons(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    screen.text([25.0, 82.0, 110.0, 24.0], "Trade with", 16.0, MUTED);
    let others = (0..state.players().len())
        .map(PlayerId::from_index)
        .filter(|&player| player != state.active_player());
    for (slot, player) in others.enumerate() {
        let colour = state.player(player).colour;
        let rect = [140.0 + 146.0 * slot as f32, 76.0, 136.0, 35.0];
        let label = format!("{} · {}", player_label(player), colour_name(colour));
        let id = TradeClick::Recipient(player).id();
        screen.button(rect, &label, Some(&id), player == draft.recipient);
    }
}

fn headers(screen: &mut Screen<'_>, left: &str, middle: &str) {
    screen.text([25.0, 124.0, 120.0, 24.0], "Resource", 14.0, MUTED);
    screen.text([160.0, 124.0, 120.0, 24.0], left, 14.0, MUTED);
    screen.text([320.0, 124.0, 120.0, 24.0], middle, 14.0, MUTED);
    screen.text([480.0, 124.0, 100.0, 24.0], "Your hand", 14.0, MUTED);
}

fn stepper(
    screen: &mut Screen<'_>,
    state: &GameState,
    draft: &OfferDraft,
    at: UiPoint,
    side: Side,
    resource: Resource,
) {
    let held = draft.side(side).get(resource);
    let click = |step| TradeClick::Adjust {
        side,
        resource,
        step,
    };
    let fewer = (held > 0).then(|| click(Step::Fewer).id());
    let more = draft
        .can_add(state, side, resource)
        .then(|| click(Step::More).id());
    screen.button([at.x, at.y, 34.0, 34.0], "-", fewer.as_deref(), false);
    count(screen, UiPoint::new(at.x + 40.0, at.y), held);
    screen.button([at.x + 82.0, at.y, 34.0, 34.0], "+", more.as_deref(), false);
}

fn count(screen: &mut Screen<'_>, at: UiPoint, value: u32) {
    screen.text([at.x, at.y + 7.0, 40.0, 24.0], value.to_string(), 17.0, INK);
}

fn rejection_message(rejection: Rejection, proposer: PlayerId) -> String {
    match rejection {
        Rejection::EmptyTradeSide => "Choose cards to give and cards to want.".to_owned(),
        Rejection::SameResourceTrade => "Give and want different resources.".to_owned(),
        Rejection::TradeWithSelf => "Choose another player to trade with.".to_owned(),
        Rejection::TradeCannotAfford { player, .. } if player == proposer => {
            format!("{} does not hold the cards offered.", player_label(player))
        }
        Rejection::TradeCannotAfford { player, .. } => {
            format!("{} does not hold the cards wanted.", player_label(player))
        }
        _ => "Trading is not allowed now.".to_owned(),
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
