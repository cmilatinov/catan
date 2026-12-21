//! Trade dialogs between two players on one shared screen.
//!
//! The active player builds an offer by clicking cards: the cards they give from their
//! hand, fanned along the bottom of the screen, and the cards they ask for from a row of
//! the five resources. They pick who receives it, and the screen asks to be handed to the
//! recipient, who sees the offer as cards over their own hand and accepts or declines.
//! It then asks to be handed back. Every offer and answer goes through
//! [`GameState::apply`], so the dialog allows only what the rules accept.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::BANK_PER_RESOURCE;
use crate::rules::{
    Action, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts, TradeOffer,
};

use super::hand::CardId;
use super::screens::{
    self, colour_name, dialog_title, handover, player_label, ResourceRow, RowCards, Screen,
};
use super::style::{COLUMN, GOLD, MUTED, NOTE, STATUS};
use super::trade_hand::{self, TradeHand};

/// The turn panel's Trade button, which opens the offer dialog during the main phase.
pub(super) const TRADE_OPEN: &str = "catan-trade-open";

const WIDTH: f32 = 840.0;
const CARD_WIDTH: f32 = 66.0;
const RECIPIENT_TOP: f32 = 76.0;
const HEADER_TOP: f32 = 128.0;
const ROW_TOP: f32 = 162.0;
/// The left edge of the right-hand column: what the proposer asks for.
const RIGHT_COLUMN: f32 = 445.0;
const NOTE_TOP: f32 = 252.0;
const STATUS_TOP: f32 = 282.0;
const BUTTON_TOP: f32 = 318.0;
const HEIGHT: f32 = 374.0;

/// The row that counts the cards picked from the hand to give. A click on one of its
/// cards picks one more card of that resource from the hand.
const GIVE_ROW: ResourceRow = ResourceRow { name: "trade-give" };
/// The row of the cards asked for. A click on a card asks for one more, and a click on
/// its count asks for one fewer.
const WANT_ROW: ResourceRow = ResourceRow { name: "trade-want" };

/// Where the trade dialog is. The open offer itself lives in the rules'
/// [`Phase::TradeResponse`]; this only tracks who the screen is shown to.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OfferDraft {
    recipient: PlayerId,
    /// The proposer's hand, with the cards they give picked.
    give: TradeHand,
    want: ResourceCounts,
}

/// A click in the trade dialogs: a button, a card of the hand or a card of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TradeClick {
    Open,
    Cancel,
    Recipient(PlayerId),
    /// A card of the proposer's hand, to give or take back.
    Card(CardId),
    /// A card of the give row, to give one more of its resource from the hand.
    Give(Resource),
    /// A card of the want row, to ask for one more of its resource.
    Want(Resource),
    /// The count on a card of the want row, to ask for one fewer.
    Unwant(Resource),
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
            Self::Card(card) => format!("catan-trade-card-{:?}-{}", card.face, card.copy),
            Self::Give(resource) => GIVE_ROW.card_id(resource),
            Self::Want(resource) => WANT_ROW.card_id(resource),
            Self::Unwant(resource) => WANT_ROW.badge_id(resource),
            Self::Send => "catan-trade-send".to_owned(),
            Self::Reveal => "catan-trade-reveal".to_owned(),
            Self::Accept => "catan-trade-accept".to_owned(),
            Self::Decline => "catan-trade-decline".to_owned(),
            Self::Continue => "catan-trade-continue".to_owned(),
        }
    }

    /// Every HUD element the dialogs can show in a game of `players` players.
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
        let rows = Resource::ALL.into_iter().flat_map(|resource| {
            [
                Self::Give(resource),
                Self::Want(resource),
                Self::Unwant(resource),
            ]
        });
        fixed.into_iter().chain(recipients).chain(rows)
    }
}

impl OfferDraft {
    fn new(state: &GameState) -> Self {
        let active = state.active_player();
        Self {
            recipient: PlayerId::from_index((active.index() + 1) % state.players().len()),
            give: TradeHand::new(active),
            want: ResourceCounts::default(),
        }
    }

    /// The cards picked from the hand to give, counted by resource.
    fn give(&self) -> ResourceCounts {
        self.give.resources()
    }

    /// Whether the proposer may ask for one more `resource`: no more than the bank holds
    /// in all.
    fn can_want(&self, resource: Resource) -> bool {
        self.want.get(resource) < BANK_PER_RESOURCE
    }

    /// Applies a click on a recipient or a card. Other clicks change nothing.
    fn edit(&mut self, state: &GameState, click: TradeClick) {
        match click {
            TradeClick::Recipient(recipient) if recipient != state.active_player() => {
                self.recipient = recipient;
            }
            TradeClick::Card(card) => self.give.toggle(card),
            TradeClick::Give(resource) => self.give.pick(state, resource),
            TradeClick::Want(resource) if self.can_want(resource) => self.want.add(resource, 1),
            TradeClick::Unwant(resource) if self.want.get(resource) > 0 => {
                self.want.remove(resource, 1);
            }
            _ => {}
        }
    }

    fn check(&self, state: &GameState) -> Result<(), Rejection> {
        state.check_offer(self.recipient, self.give(), self.want)
    }

    fn action(&self, state: &GameState) -> Action {
        Action::offer_trade(
            state.active_player(),
            self.recipient,
            self.give(),
            self.want,
        )
    }
}

impl TradeDialog {
    /// Follows the pointer over the proposer's hand and applies the trade click made this
    /// frame, if any.
    pub(super) fn update(&mut self, state: &mut GameState, input: &Input) {
        if let Self::Building(draft) = self {
            draft.give.hover(state, input);
        }
        if let Some(click) = self.click(state, input) {
            self.handle(state, click);
        }
    }

    /// The click made this frame: a HUD element, or a press on a card of the hand.
    fn click(&self, state: &GameState, input: &Input) -> Option<TradeClick> {
        let hud =
            TradeClick::all(state.players().len()).find(|click| input.hud_clicked(&click.id()));
        hud.or_else(|| match self {
            Self::Building(draft) => draft.give.pressed(state, input).map(TradeClick::Card),
            _ => None,
        })
    }

    fn handle(&mut self, state: &mut GameState, click: TradeClick) {
        self.follow(state);
        *self = match (std::mem::take(self), click) {
            (Self::Closed, TradeClick::Open) if state.phase() == Phase::Main => {
                Self::Building(OfferDraft::new(state))
            }
            (Self::Building(_), TradeClick::Cancel) => Self::Closed,
            (Self::Building(draft), TradeClick::Send) => match state.apply(&draft.action(state)) {
                Ok(_) => Self::PassToRecipient,
                Err(_) => Self::Building(draft),
            },
            (Self::Building(mut draft), click) => {
                draft.edit(state, click);
                Self::Building(draft)
            }
            (Self::PassToRecipient, TradeClick::Reveal) => Self::Responding,
            (Self::Responding, TradeClick::Accept) => answer(state, true),
            (Self::Responding, TradeClick::Decline) => answer(state, false),
            (Self::PassBack { .. }, TradeClick::Continue) => Self::Closed,
            (dialog, _) => dialog,
        };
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
        let mut dialog = self.clone();
        dialog.follow(state);
        match dialog {
            Self::Closed => None,
            Self::Building(draft) => Some(offer_view(ui, viewport, state, &draft)),
            Self::PassToRecipient => state.pending_trade().map(|offer| {
                let note = format!("{} offers a trade.", player_label(offer.proposer));
                handover(
                    ui,
                    viewport,
                    state,
                    offer.recipient,
                    &note,
                    &TradeClick::Reveal.id(),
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
                    &TradeClick::Continue.id(),
                ))
            }
        }
    }
}

/// The recipient's answer to the open offer. A refused answer keeps the dialog.
fn answer(state: &mut GameState, accepted: bool) -> TradeDialog {
    let Some(offer) = state.pending_trade() else {
        return TradeDialog::Closed;
    };
    let action = if accepted {
        Action::accept_trade(offer.recipient)
    } else {
        Action::decline_trade(offer.recipient)
    };
    match state.apply(&action) {
        Ok(_) => TradeDialog::PassBack { offer, accepted },
        Err(_) => TradeDialog::Responding,
    }
}

/// A dialog screen above the hand, framed.
fn dialog_screen<'a>(ui: &'a mut UiArena, viewport: UiRect, state: &GameState) -> Screen<'a> {
    let area = screens::above_hand(viewport, state, WIDTH, HEIGHT);
    let mut screen = Screen::centered_in(ui, viewport, area, WIDTH, HEIGHT);
    screen.frame(WIDTH, HEIGHT);
    screen
}

fn offer_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    draft: &OfferDraft,
) -> UiNodeHandle {
    let mut screen = dialog_screen(ui, viewport, state);
    let proposer = state.active_player();
    let title = format!("{} offers a trade", player_label(proposer));
    dialog_title(&mut screen, state, proposer, &title);
    recipient_buttons(&mut screen, state, draft);
    headers(&mut screen, "You give", "You ask for");
    offer_rows(&mut screen, state, draft);
    let note = "Click your cards to give them · click a card here to ask, its count for fewer";
    screen.text([25.0, NOTE_TOP, WIDTH - 50.0, 24.0], note, NOTE);
    offer_footer(&mut screen, state, draft);
    let root = screen.root;
    let hand = draft.give.view(ui, viewport, state);
    root.child(ui, hand)
}

/// The give row, counting the cards picked from the hand, and the want row.
fn offer_rows(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    let can_give = |resource| draft.give.can_pick(state, resource);
    let give = RowCards {
        counts: Some(draft.give()),
        takes: &can_give,
    };
    screen.resource_row(GIVE_ROW, UiPoint::new(25.0, ROW_TOP), CARD_WIDTH, give);
    let can_want = |resource| draft.can_want(resource);
    let want = RowCards {
        counts: Some(draft.want),
        takes: &can_want,
    };
    let at = UiPoint::new(RIGHT_COLUMN, ROW_TOP);
    screen.resource_row(WANT_ROW, at, CARD_WIDTH, want);
    screen.badge_buttons(WANT_ROW, at, CARD_WIDTH, draft.want);
}

fn offer_footer(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    let status = draft.check(state);
    let message = match status {
        Ok(()) => format!("{} sees the offer next.", player_label(draft.recipient)),
        Err(rejection) => rejection_message(rejection, state.active_player()),
    };
    let colour = if status.is_ok() { GOLD } else { MUTED };
    let rect = [25.0, STATUS_TOP, WIDTH - 50.0, 24.0];
    screen.text(rect, message, STATUS.coloured(colour));
    let cancel = TradeClick::Cancel.id();
    screen.button(
        [25.0, BUTTON_TOP, 180.0, 42.0],
        "Cancel",
        Some(&cancel),
        false,
    );
    let send = status.is_ok().then(|| TradeClick::Send.id());
    let rect = [WIDTH - 205.0, BUTTON_TOP, 180.0, 42.0];
    screen.button(rect, "Offer", send.as_deref(), status.is_ok());
}

fn response_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    offer: &TradeOffer,
    recipient: PlayerId,
) -> UiNodeHandle {
    let mut screen = dialog_screen(ui, viewport, state);
    let title = format!("{} offers you a trade", player_label(offer.proposer));
    dialog_title(&mut screen, state, offer.proposer, &title);
    let note = format!("Showing the hand of {}", player_label(recipient));
    screen.text([25.0, RECIPIENT_TOP, WIDTH - 50.0, 26.0], note, NOTE);
    headers(&mut screen, "You get", "You give");
    screen.offer_cards(UiPoint::new(25.0, ROW_TOP), CARD_WIDTH, offer.give);
    let right = UiPoint::new(RIGHT_COLUMN, ROW_TOP);
    screen.offer_cards(right, CARD_WIDTH, offer.want);
    response_footer(&mut screen, state, offer);
    let root = screen.root;
    let hand = trade_hand::shown(ui, viewport, state, recipient);
    root.child(ui, hand)
}

fn response_footer(screen: &mut Screen<'_>, state: &GameState, offer: &TradeOffer) {
    let accept = state.check_accept();
    if let Err(rejection) = accept {
        let message = rejection_message(rejection, offer.proposer);
        screen.text([25.0, STATUS_TOP, WIDTH - 50.0, 24.0], message, STATUS);
    }
    let decline = TradeClick::Decline.id();
    screen.button(
        [25.0, BUTTON_TOP, 180.0, 42.0],
        "Decline",
        Some(&decline),
        false,
    );
    let accept_id = accept.is_ok().then(|| TradeClick::Accept.id());
    let rect = [WIDTH - 205.0, BUTTON_TOP, 180.0, 42.0];
    screen.button(rect, "Accept", accept_id.as_deref(), accept.is_ok());
}

fn recipient_buttons(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    screen.text([25.0, RECIPIENT_TOP + 6.0, 110.0, 24.0], "Trade with", NOTE);
    let others = (0..state.players().len())
        .map(PlayerId::from_index)
        .filter(|&player| player != state.active_player());
    for (slot, player) in others.enumerate() {
        let colour = state.player(player).colour;
        let rect = [140.0 + 146.0 * slot as f32, RECIPIENT_TOP, 136.0, 35.0];
        let label = format!("{} · {}", player_label(player), colour_name(colour));
        let id = TradeClick::Recipient(player).id();
        screen.button(rect, &label, Some(&id), player == draft.recipient);
    }
}

fn headers(screen: &mut Screen<'_>, left: &str, right: &str) {
    screen.text([25.0, HEADER_TOP, 370.0, 24.0], left, COLUMN);
    screen.text([RIGHT_COLUMN, HEADER_TOP, 370.0, 24.0], right, COLUMN);
}

fn rejection_message(rejection: Rejection, proposer: PlayerId) -> String {
    match rejection {
        Rejection::EmptyTradeSide => "Choose cards to give and cards to ask for.".to_owned(),
        Rejection::SameResourceTrade => "Give and ask for different resources.".to_owned(),
        Rejection::TradeWithSelf => "Choose another player to trade with.".to_owned(),
        Rejection::TradeCannotAfford { player, .. } if player == proposer => {
            format!("{} does not hold the cards offered.", player_label(player))
        }
        Rejection::TradeCannotAfford { player, .. } => {
            format!(
                "{} does not hold the cards asked for.",
                player_label(player)
            )
        }
        _ => "Trading is not allowed now.".to_owned(),
    }
}

#[cfg(test)]
mod tests;
