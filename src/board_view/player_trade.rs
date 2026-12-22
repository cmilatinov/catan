//! Trade dialogs between players.
//!
//! The active player builds an offer by clicking cards: the cards they give from their
//! hand, fanned along the bottom of the screen, and the cards they ask for from a row of
//! the five resources. The offer goes to every other player: in hot-seat the screen asks to
//! be handed to each in turn, who sees the offer as cards over their own hand and accepts or
//! declines. It then asks to be handed back to the proposer, who trades with one player
//! who accepted, or withdraws the offer. In an online game everyone else answers on their
//! own screen at once while the proposer watches the answers come in. Every offer, answer
//! and pick is an action the session sends to the game.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::BANK_PER_RESOURCE;
use crate::rules::{
    Action, GameState, Phase, PlayerId, Rejection, Resource, ResourceCounts, TradeAnswer,
    TradeOffer,
};

use super::bank_trade::BANK_OPEN;
use super::hand::CardId;
use super::hand_motion::DialogHand;
use super::local_seat::LocalSeat;
use super::screens::{
    self, dialog_title, handover, player_label, ResourceRow, RowCards, Screen, BUTTON_HEIGHT,
    DIALOG_PADDING,
};
use super::style::{CAPTION, LABEL, NOTE};
use super::trade_hand::TradeHand;
use super::trade_tabs::{trade_tabs, TradeTab, BUTTON_WIDTH, CARD_WIDTH, RIGHT_COLUMN, WIDTH};

/// The Trade button, which opens the offer dialog during the main phase.
pub(super) const TRADE_OPEN: &str = "catan-trade-open";

const HEADER_TOP: f32 = 46.0;
const ROW_TOP: f32 = 78.0;
const STATUS_TOP: f32 = 140.0;
const BUTTON_TOP: f32 = 172.0;
const HEIGHT: f32 = BUTTON_TOP + BUTTON_HEIGHT + DIALOG_PADDING;
const PARTNER_WIDTH: f32 = 146.0;
const PARTNER_GAP: f32 = 8.0;

/// The row that counts the cards picked from the hand to give. A click on one of its
/// cards picks one more card of that resource from the hand.
const GIVE_ROW: ResourceRow = ResourceRow { name: "trade-give" };
/// The row of the cards asked for. A click on a card asks for one more, and a click on
/// its count asks for one fewer.
const WANT_ROW: ResourceRow = ResourceRow { name: "trade-want" };

/// Where the trade dialog is. The open offer and its answers live in the rules'
/// [`Phase::TradeResponse`]; this only tracks who the screen is shown to.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) enum TradeDialog {
    #[default]
    Closed,
    /// The active player is building an offer.
    Building(OfferDraft),
    /// The offer is open and the screen waits to be handed to `player`, who answers next.
    PassTo { player: PlayerId },
    /// `player` sees the offer and their own hand.
    Responding { player: PlayerId },
    /// Every other player answered and the screen waits to be handed back to the
    /// proposer.
    PassBack,
    /// The proposer picks a player who accepted, or withdraws the offer.
    Choosing,
}

/// An offer the active player is still editing, from the proposer's side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OfferDraft {
    /// The proposer's hand, with the cards they give picked.
    give: TradeHand,
    want: ResourceCounts,
}

/// A click in the trade dialogs: a button, a card of the hand or a card of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TradeClick {
    Open,
    /// The Bank tab, which leaves this dialog for the bank trade.
    Bank,
    Cancel,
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
    /// The proposer trades with a player who accepted.
    Partner(PlayerId),
    /// The proposer withdraws the open offer.
    Withdraw,
}

impl TradeClick {
    fn id(self) -> String {
        match self {
            Self::Open => TRADE_OPEN.to_owned(),
            Self::Bank => BANK_OPEN.to_owned(),
            Self::Cancel => "catan-trade-cancel".to_owned(),
            Self::Partner(player) => format!("catan-trade-partner-{}", player.0),
            Self::Withdraw => "catan-trade-withdraw".to_owned(),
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
            Self::Bank,
            Self::Cancel,
            Self::Send,
            Self::Reveal,
            Self::Accept,
            Self::Decline,
            Self::Continue,
            Self::Withdraw,
        ];
        let partners = (0..players).map(|seat| Self::Partner(PlayerId::from_index(seat)));
        let rows = Resource::ALL.into_iter().flat_map(|resource| {
            [
                Self::Give(resource),
                Self::Want(resource),
                Self::Unwant(resource),
            ]
        });
        fixed.into_iter().chain(partners).chain(rows)
    }
}

impl OfferDraft {
    fn new(state: &GameState) -> Self {
        Self {
            give: TradeHand::new(state.active_player()),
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

    /// Applies a click on a card. Other clicks change nothing.
    fn edit(&mut self, state: &GameState, click: TradeClick) {
        match click {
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
        state.check_offer(self.give(), self.want)
    }

    fn action(&self, state: &GameState) -> Action {
        Action::offer_trade(state.active_player(), self.give(), self.want)
    }
}

impl TradeDialog {
    /// Follows the pointer over the proposer's hand, carries out the trade click made this
    /// frame and returns the action it asks the game for, if any.
    pub(super) fn update(
        &mut self,
        state: &GameState,
        seat: LocalSeat,
        input: &Input,
    ) -> Option<Action> {
        if let Self::Building(draft) = self {
            draft.give.hover(state, input);
        }
        let click = self.click(state, input)?;
        self.clicked(state, seat, click)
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

    /// Carries out `click` and returns the action it asks the game for, if any. The dialog
    /// moves on once the game applied the action, through [`Self::follow`].
    fn clicked(&mut self, state: &GameState, seat: LocalSeat, click: TradeClick) -> Option<Action> {
        self.follow(state, seat);
        let active = state.active_player();
        match (&mut *self, click) {
            (Self::Closed, TradeClick::Open)
                if seat.acts(state) && state.phase() == Phase::Main =>
            {
                *self = Self::Building(OfferDraft::new(state));
            }
            (Self::Building(_), TradeClick::Cancel | TradeClick::Bank) => *self = Self::Closed,
            (Self::Building(draft), TradeClick::Send) => return Some(draft.action(state)),
            (Self::Building(draft), click) => draft.edit(state, click),
            (Self::PassTo { player }, TradeClick::Reveal) => {
                *self = Self::Responding { player: *player };
            }
            (Self::Responding { player }, TradeClick::Accept) => {
                return Some(Action::accept_trade(*player));
            }
            (Self::Responding { player }, TradeClick::Decline) => {
                return Some(Action::decline_trade(*player));
            }
            (Self::PassBack, TradeClick::Continue) => *self = Self::Choosing,
            (Self::Choosing, TradeClick::Partner(partner)) => {
                return Some(Action::confirm_trade(active, partner));
            }
            (Self::Choosing, TradeClick::Withdraw) => return Some(Action::cancel_trade(active)),
            _ => {}
        }
        None
    }

    /// Keeps the dialog in step with an offer opened, answered or closed in the game.
    pub(super) fn follow(&mut self, state: &GameState, seat: LocalSeat) {
        match seat {
            LocalSeat::HotSeat => self.pass_around(state),
            LocalSeat::Fixed(player) => self.follow_at_seat(state, player),
        }
    }

    /// The dialog on `player`'s own screen: the proposer picks as answers come in, everyone
    /// else answers once, and nothing is handed over.
    fn follow_at_seat(&mut self, state: &GameState, player: PlayerId) {
        match state.pending_trade() {
            Some(offer) if offer.proposer == player => *self = Self::Choosing,
            Some(_) if !state.trade_answers().contains_key(&player) => {
                *self = Self::Responding { player };
            }
            None if matches!(self, Self::Building(_)) => {}
            Some(_) | None => *self = Self::Closed,
        }
    }

    /// The dialog on a shared screen, which goes to each player still to answer and then
    /// back to the proposer.
    fn pass_around(&mut self, state: &GameState) {
        let open = state.pending_trade().is_some();
        match self {
            Self::Closed | Self::Building(_) if open => *self = next_answer(state),
            Self::PassTo { player } | Self::Responding { player }
                if state.trade_answers().contains_key(player) =>
            {
                *self = next_answer(state);
            }
            Self::PassTo { .. } | Self::Responding { .. } | Self::PassBack | Self::Choosing
                if !open =>
            {
                *self = Self::Closed;
            }
            _ => {}
        }
    }

    /// The only hand the open dialog shows: the proposer's while building or choosing, the
    /// answering player's while they answer, and none while the screen changes hands.
    pub(super) fn hand(
        &self,
        state: &GameState,
        seat: LocalSeat,
        viewport: UiRect,
    ) -> Option<DialogHand> {
        let mut dialog = self.clone();
        dialog.follow(state, seat);
        let hand_of = |player| TradeHand::new(player).shown(state, viewport);
        match dialog {
            Self::Closed => None,
            Self::Building(draft) => Some(DialogHand::Shown(draft.give.shown(state, viewport))),
            Self::Choosing => Some(DialogHand::Shown(hand_of(state.active_player()))),
            Self::Responding { player } => Some(DialogHand::Shown(hand_of(player))),
            Self::PassTo { .. } | Self::PassBack => Some(DialogHand::Covered),
        }
    }

    pub(super) fn hud(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
        seat: LocalSeat,
    ) -> Option<UiNodeHandle> {
        let mut dialog = self.clone();
        dialog.follow(state, seat);
        match dialog {
            Self::Closed => None,
            Self::Building(draft) => Some(offer_view(ui, viewport, state, &draft)),
            Self::PassTo { player } => state.pending_trade().map(|offer| {
                let note = format!(
                    "{} offers a trade to everyone.",
                    player_label(state, offer.proposer)
                );
                handover(ui, viewport, state, player, &note, &TradeClick::Reveal.id())
            }),
            Self::Responding { player } => state
                .pending_trade()
                .map(|offer| response_view(ui, viewport, state, &offer, player)),
            Self::PassBack => state.pending_trade().map(|offer| {
                let note = format!("Every player answered. {}", accepted_note(state));
                handover(
                    ui,
                    viewport,
                    state,
                    offer.proposer,
                    &note,
                    &TradeClick::Continue.id(),
                )
            }),
            Self::Choosing => state
                .pending_trade()
                .map(|offer| choose_view(ui, viewport, state, &offer)),
        }
    }
}

/// The dialog while the offer is open: handed to the next player still to answer, or
/// back to the proposer once everyone has.
fn next_answer(state: &GameState) -> TradeDialog {
    match state.trade_responders_left().first() {
        Some(&player) => TradeDialog::PassTo { player },
        None => TradeDialog::PassBack,
    }
}

/// Who accepted the open offer, in a sentence.
fn accepted_note(state: &GameState) -> String {
    let acceptors: Vec<&str> = state
        .trade_acceptors()
        .into_iter()
        .map(|player| player_label(state, player))
        .collect();
    match acceptors.as_slice() {
        [] if state.trade_responders_left().is_empty() => "Nobody accepted.".to_owned(),
        [] => "Nobody has accepted yet.".to_owned(),
        [one] => format!("{one} accepted."),
        [many @ .., last] => format!("{} and {last} accepted.", many.join(", ")),
    }
}

/// A dialog screen above the hand, framed.
fn dialog_screen<'a>(ui: &'a mut UiArena, viewport: UiRect, state: &GameState) -> Screen<'a> {
    let area = screens::above_hand(viewport, state);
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
    let title = format!("{} offers a trade", player_label(state, proposer));
    dialog_title(&mut screen, state, proposer, &title);
    trade_tabs(&mut screen, TradeTab::Players);
    headers(
        &mut screen,
        "You give",
        "You ask for · click a count to lower it",
    );
    offer_rows(&mut screen, state, draft);
    offer_footer(&mut screen, state, draft);
    screen.root
}

/// The give row, counting the cards picked from the hand, and the want row.
fn offer_rows(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    let can_give = |resource| draft.give.can_pick(state, resource);
    let give = RowCards {
        counts: Some(draft.give()),
        takes: &can_give,
    };
    screen.resource_row(
        GIVE_ROW,
        UiPoint::new(DIALOG_PADDING, ROW_TOP),
        CARD_WIDTH,
        give,
    );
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
        Ok(()) => "Ready to offer.".to_owned(),
        Err(rejection) => rejection_message(state, rejection, state.active_player()),
    };
    let style = if status.is_ok() { LABEL } else { NOTE };
    screen.text(status_line(), message, style);
    let cancel = TradeClick::Cancel.id();
    screen.button(left_button(), "Cancel", Some(&cancel), false);
    let send = status.is_ok().then(|| TradeClick::Send.id());
    screen.button(right_button(), "Offer", send.as_deref(), status.is_ok());
}

fn response_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    offer: &TradeOffer,
    recipient: PlayerId,
) -> UiNodeHandle {
    let mut screen = dialog_screen(ui, viewport, state);
    let (proposer, answering) = (
        player_label(state, offer.proposer),
        player_label(state, recipient),
    );
    let title = format!("{proposer} offers {answering} a trade");
    dialog_title(&mut screen, state, offer.proposer, &title);
    headers(&mut screen, "You get", "You give");
    screen.offer_cards(
        UiPoint::new(DIALOG_PADDING, ROW_TOP),
        CARD_WIDTH,
        offer.give,
    );
    let right = UiPoint::new(RIGHT_COLUMN, ROW_TOP);
    screen.offer_cards(right, CARD_WIDTH, offer.want);
    response_footer(&mut screen, state, offer, recipient);
    screen.root
}

fn response_footer(
    screen: &mut Screen<'_>,
    state: &GameState,
    offer: &TradeOffer,
    recipient: PlayerId,
) {
    let accept = state.check_accept(recipient);
    if let Err(rejection) = accept {
        let message = rejection_message(state, rejection, offer.proposer);
        screen.text(status_line(), message, NOTE);
    }
    let decline = TradeClick::Decline.id();
    screen.button(left_button(), "Decline", Some(&decline), false);
    let accept_id = accept.is_ok().then(|| TradeClick::Accept.id());
    let accepts = accept.is_ok();
    screen.button(right_button(), "Accept", accept_id.as_deref(), accepts);
}

/// The proposer's pick: the offer as cards, every answer, and a button to trade with each
/// player who accepted.
fn choose_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    offer: &TradeOffer,
) -> UiNodeHandle {
    let mut screen = dialog_screen(ui, viewport, state);
    let title = format!(
        "{} picks a trade partner",
        player_label(state, offer.proposer)
    );
    dialog_title(&mut screen, state, offer.proposer, &title);
    headers(&mut screen, "You give", "You get");
    screen.offer_cards(
        UiPoint::new(DIALOG_PADDING, ROW_TOP),
        CARD_WIDTH,
        offer.give,
    );
    let right = UiPoint::new(RIGHT_COLUMN, ROW_TOP);
    screen.offer_cards(right, CARD_WIDTH, offer.want);
    screen.text(status_line(), accepted_note(state), NOTE);
    let withdraw = TradeClick::Withdraw.id();
    screen.button(left_button(), "Withdraw", Some(&withdraw), false);
    partner_buttons(&mut screen, state, offer);
    screen.root
}

/// One button per other player: a pick for each who accepted, their answer otherwise.
fn partner_buttons(screen: &mut Screen<'_>, state: &GameState, offer: &TradeOffer) {
    let others = (0..state.players().len())
        .map(PlayerId::from_index)
        .filter(|&player| player != offer.proposer);
    for (slot, player) in others.enumerate() {
        let first = DIALOG_PADDING + BUTTON_WIDTH + PARTNER_GAP;
        let x = first + (PARTNER_WIDTH + PARTNER_GAP) * slot as f32;
        let rect = [x, BUTTON_TOP, PARTNER_WIDTH, BUTTON_HEIGHT];
        let name = player_label(state, player);
        let pickable = state.check_confirm(player).is_ok();
        let label = match state.trade_answers().get(&player) {
            Some(TradeAnswer::Accept) => format!("Trade with {name}"),
            Some(TradeAnswer::Decline) => format!("{name} declined"),
            None => format!("{name} · waiting"),
        };
        let id = pickable.then(|| TradeClick::Partner(player).id());
        screen.button(rect, &label, id.as_deref(), pickable);
    }
}

fn headers(screen: &mut Screen<'_>, left: &str, right: &str) {
    let width = ResourceRow::width(CARD_WIDTH);
    screen.text([DIALOG_PADDING, HEADER_TOP, width, 20.0], left, CAPTION);
    screen.text([RIGHT_COLUMN, HEADER_TOP, width, 20.0], right, CAPTION);
}

/// The line under the cards.
fn status_line() -> [f32; 4] {
    let width = WIDTH - 2.0 * DIALOG_PADDING;
    [DIALOG_PADDING, STATUS_TOP, width, 24.0]
}

fn left_button() -> [f32; 4] {
    [DIALOG_PADDING, BUTTON_TOP, BUTTON_WIDTH, BUTTON_HEIGHT]
}

fn right_button() -> [f32; 4] {
    let left = WIDTH - DIALOG_PADDING - BUTTON_WIDTH;
    [left, BUTTON_TOP, BUTTON_WIDTH, BUTTON_HEIGHT]
}

fn rejection_message(state: &GameState, rejection: Rejection, proposer: PlayerId) -> String {
    match rejection {
        Rejection::EmptyTradeSide => "Choose cards to give and cards to ask for.".to_owned(),
        Rejection::SameResourceTrade => "Give and ask for different resources.".to_owned(),

        Rejection::TradeCannotAfford { player, .. } if player == proposer => {
            format!(
                "{} does not hold the cards offered.",
                player_label(state, player)
            )
        }
        Rejection::TradeCannotAfford { player, .. } => {
            format!(
                "{} does not hold the cards asked for.",
                player_label(state, player)
            )
        }
        _ => "Trading is not allowed now.".to_owned(),
    }
}

#[cfg(test)]
mod tests;
