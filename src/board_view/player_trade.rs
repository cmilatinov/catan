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
    color_swatch, dialog_title, handover, player_label, ButtonRole, FooterAction, ResourceRow,
    RowCards, Screen, BUTTON_HEIGHT, DIALOG_PADDING,
};
use super::style::{CAPTION, LABEL, NOTE};
use super::trade_hand::TradeHand;
use super::trade_tabs::{
    lowering_at, row_card_at, trade_screen, trade_tabs, TradeTab, CARD_WIDTH, COUNT_HINTS,
    RIGHT_COLUMN, TITLE_RIGHT, WIDTH,
};

/// The Trade button, which opens the offer dialog during the main phase.
pub(super) const TRADE_OPEN: &str = "catan-trade-open";

const HEADER_TOP: f32 = 46.0;
const ROW_TOP: f32 = 78.0;
const STATUS_TOP: f32 = 140.0;
const BUTTON_TOP: f32 = 172.0;
const HEIGHT: f32 = BUTTON_TOP + BUTTON_HEIGHT + DIALOG_PADDING;

/// The players to trade with: a button for each, side by side, with their answer below it.
const PARTNER_TOP: f32 = STATUS_TOP + 6.0;
const PARTNER_GAP: f32 = 16.0;
const PARTNER_SWATCH: f32 = 12.0;
const PARTNER_SWATCH_GAP: f32 = 8.0;
const ANSWER_TOP: f32 = PARTNER_TOP + BUTTON_HEIGHT + 4.0;
const ANSWER_HEIGHT: f32 = 20.0;
const CHOOSE_BUTTON_TOP: f32 = ANSWER_TOP + ANSWER_HEIGHT + 14.0;
const CHOOSE_HEIGHT: f32 = CHOOSE_BUTTON_TOP + BUTTON_HEIGHT + DIALOG_PADDING;

/// The row that counts the cards picked from the hand to give. A left click on one of its
/// cards picks one more card of that resource from the hand, and a right click takes one
/// back.
const GIVE_ROW: ResourceRow = ResourceRow { name: "trade-give" };
/// The row of the cards asked for. A left click on a card asks for one more, and a right
/// click for one fewer.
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

/// Where the two rows are, in dialog units.
const GIVE_AT: UiPoint = UiPoint {
    x: DIALOG_PADDING,
    y: ROW_TOP,
};
const WANT_AT: UiPoint = UiPoint {
    x: RIGHT_COLUMN,
    y: ROW_TOP,
};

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
        let rows = Resource::ALL
            .into_iter()
            .flat_map(|resource| [Self::Give(resource), Self::Want(resource)]);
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
            _ => {}
        }
    }

    /// Lowers the count of the row card under `point`, in dialog units.
    fn lower_at(&mut self, point: UiPoint) {
        if let Some(resource) = row_card_at(GIVE_AT, point) {
            self.give.unpick(resource);
        }
        if let Some(resource) = row_card_at(WANT_AT, point) {
            if self.want.get(resource) > 0 {
                self.want.remove(resource, 1);
            }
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
    /// Carries out the trade click made this frame, or the click on `card` of the hand, and
    /// returns the action it asks the game for, if any.
    pub(super) fn update(
        &mut self,
        state: &GameState,
        seat: LocalSeat,
        input: &Input,
        card: Option<CardId>,
    ) -> Option<Action> {
        if let Self::Building(draft) = self {
            if let Some(point) = lowering_at(state, input, HEIGHT) {
                draft.lower_at(point);
            }
        }
        let click = self.click(state, input, card)?;
        self.clicked(state, seat, click)
    }

    /// The click made this frame: a HUD element, or `card` of the hand.
    fn click(&self, state: &GameState, input: &Input, card: Option<CardId>) -> Option<TradeClick> {
        let hud =
            TradeClick::all(state.players().len()).find(|click| input.hud_clicked(&click.id()));
        hud.or_else(|| self.card_click(card?))
    }

    /// The click on `card` of the hand, which takes only resources and only while the
    /// proposer builds an offer.
    fn card_click(&self, card: CardId) -> Option<TradeClick> {
        let picks = matches!(self, Self::Building(_)) && card.is_resource();
        picks.then_some(TradeClick::Card(card))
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
    pub(super) fn hand(&self, state: &GameState, seat: LocalSeat) -> Option<DialogHand> {
        let mut dialog = self.clone();
        dialog.follow(state, seat);
        let hand_of = |player| TradeHand::new(player).shown();
        match dialog {
            Self::Closed => None,
            Self::Building(draft) => Some(DialogHand::Shown(draft.give.shown())),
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
    let acceptors: Vec<_> = state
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
    trade_screen(ui, viewport, state, HEIGHT)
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
    dialog_title(&mut screen, state, proposer, &title, TITLE_RIGHT);
    trade_tabs(&mut screen, TradeTab::Players);
    headers(&mut screen, "You give", "You ask for");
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
    screen.resource_row(GIVE_ROW, GIVE_AT, CARD_WIDTH, give);
    let can_want = |resource| draft.can_want(resource);
    let want = RowCards {
        counts: Some(draft.want),
        takes: &can_want,
    };
    screen.resource_row(WANT_ROW, WANT_AT, CARD_WIDTH, want);
}

fn offer_footer(screen: &mut Screen<'_>, state: &GameState, draft: &OfferDraft) {
    let status = draft.check(state);
    let message = match status {
        Ok(()) => "Ready to offer.".to_owned(),
        Err(rejection) => rejection_message(state, rejection, state.active_player()),
    };
    let style = if status.is_ok() { LABEL } else { NOTE };
    screen.text(status_line(), message, style);
    let send = status.is_ok().then(|| TradeClick::Send.id());
    let actions = [
        FooterAction::secondary("Cancel", Some(TradeClick::Cancel.id())),
        FooterAction::primary("Offer", send),
    ];
    screen.footer(WIDTH, BUTTON_TOP, &COUNT_HINTS, &actions);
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
    dialog_title(
        &mut screen,
        state,
        offer.proposer,
        &title,
        WIDTH - DIALOG_PADDING,
    );
    headers(&mut screen, "You get", "You give");
    screen.offer_cards(GIVE_AT, CARD_WIDTH, offer.give);
    screen.offer_cards(WANT_AT, CARD_WIDTH, offer.want);
    response_footer(&mut screen, state, offer, recipient);
    screen.root
}

fn response_footer(
    screen: &mut Screen<'_>,
    state: &GameState,
    offer: &TradeOffer,
    recipient: PlayerId,
) {
    let decline = FooterAction::destructive("Decline", Some(TradeClick::Decline.id()));
    let mut actions = vec![decline];
    match state.check_accept(recipient) {
        Ok(()) => {
            let accept = TradeClick::Accept.id();
            actions.push(FooterAction::primary("Accept", Some(accept)));
        }
        Err(rejection) => {
            let message = rejection_message(state, rejection, offer.proposer);
            screen.text(status_line(), message, NOTE);
        }
    }
    screen.footer(WIDTH, BUTTON_TOP, &[], &actions);
}

/// The proposer's pick: the offer as cards, and every other player with their answer, who can
/// be picked once they accepted.
fn choose_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    offer: &TradeOffer,
) -> UiNodeHandle {
    let mut screen = trade_screen(ui, viewport, state, CHOOSE_HEIGHT);
    let title = format!(
        "{} picks a trade partner",
        player_label(state, offer.proposer)
    );
    dialog_title(
        &mut screen,
        state,
        offer.proposer,
        &title,
        WIDTH - DIALOG_PADDING,
    );
    headers(&mut screen, "You give", "You get");
    screen.offer_cards(GIVE_AT, CARD_WIDTH, offer.give);
    screen.offer_cards(WANT_AT, CARD_WIDTH, offer.want);
    for partner in partners(state, offer) {
        partner_button(&mut screen, state, &partner);
    }
    let withdraw = FooterAction::destructive("Withdraw", Some(TradeClick::Withdraw.id()));
    screen.footer(WIDTH, CHOOSE_BUTTON_TOP, &[], &[withdraw]);
    screen.root
}

/// A player the proposer may trade with, in the row of the pick.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Partner {
    player: PlayerId,
    /// The left edge and the width of their part of the row.
    left: f32,
    width: f32,
}

/// Every other player in turn order from the proposer, each with an equal part of the row. The
/// answers never move anyone: a player who accepts just as the proposer clicks would otherwise
/// take the place of the one they meant.
fn partners(state: &GameState, offer: &TradeOffer) -> Vec<Partner> {
    let count = state.players().len();
    let others = count - 1;
    let gaps = PARTNER_GAP * others.saturating_sub(1) as f32;
    let width = (WIDTH - 2.0 * DIALOG_PADDING - gaps) / others as f32;
    (0..others)
        .map(|slot| Partner {
            player: PlayerId::from_index((offer.proposer.index() + 1 + slot) % count),
            left: DIALOG_PADDING + (width + PARTNER_GAP) * slot as f32,
            width,
        })
        .collect()
}

/// `partner`'s color, a button with their name and their answer below it.
fn partner_button(screen: &mut Screen<'_>, state: &GameState, partner: &Partner) {
    let player = partner.player;
    let swatch_top = PARTNER_TOP + (BUTTON_HEIGHT - PARTNER_SWATCH) * 0.5;
    let swatch = [partner.left, swatch_top, PARTNER_SWATCH, PARTNER_SWATCH];
    screen.panel(swatch, color_swatch(state.player(player).color));
    let indent = PARTNER_SWATCH + PARTNER_SWATCH_GAP;
    let (left, width) = (partner.left + indent, partner.width - indent);
    let id = pick_id(state, player);
    let button = [left, PARTNER_TOP, width, BUTTON_HEIGHT];
    let role = ButtonRole::Choice { chosen: false };
    screen.button(button, player_label(state, player), id.as_deref(), role);
    let answer = [left, ANSWER_TOP, width, ANSWER_HEIGHT];
    screen.centred_text(answer, answer_note(state, player), CAPTION);
}

/// The id a click on `player` takes, once the proposer may trade with them.
fn pick_id(state: &GameState, player: PlayerId) -> Option<String> {
    let pickable = state.check_confirm(player).is_ok();
    pickable.then(|| TradeClick::Partner(player).id())
}

fn answer_note(state: &GameState, player: PlayerId) -> &'static str {
    match state.trade_answers().get(&player) {
        Some(TradeAnswer::Accept) => "Accepted",
        Some(TradeAnswer::Decline) => "Declined",
        None => "Waiting",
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
