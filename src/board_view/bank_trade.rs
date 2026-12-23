//! The bank trade dialog: the active player gives cards at their best ratio for one card
//! of another resource, all by clicking cards.
//!
//! The cards given are picked from the hand, fanned along the bottom of the screen, or
//! all at once by clicking a card of the give row, which picks as many as its ratio. Each
//! card of that row shows its ratio from [`GameState::trade_ratios`], so a port the
//! player holds shows as 3:1 or 2:1. The card received is clicked in a second row. The
//! Trade button is enabled only while [`GameState::check`] accepts the chosen trade, and
//! the dialog stays open after a trade so the player can trade again.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::BANK_RATIO;
use crate::rules::{Action, Event, GameState, Phase, Rejection, Resource, ResourceCounts};

use super::hand::CardId;
use super::hand_motion::DialogHand;
use super::local_seat::LocalSeat;
use super::player_trade::TRADE_OPEN;
use super::screens::{
    dialog_title, player_label, resource_name, FooterAction, ResourceRow, RowCards, Screen,
    BUTTON_HEIGHT, DIALOG_PADDING,
};
use super::style::{CAPTION, LABEL, NOTE, PRIMARY};
use super::trade_hand::TradeHand;
use super::trade_tabs::{
    lowering_at, row_card_at, trade_screen, trade_tabs, TradeTab, CARD_WIDTH, COUNT_HINTS,
    RIGHT_COLUMN, TITLE_RIGHT, WIDTH,
};

/// The trade dialog's Bank tab, which opens this dialog during the main phase.
pub(super) const BANK_OPEN: &str = "catan-bank-open";

const HEADER_TOP: f32 = 46.0;
const ROW_TOP: f32 = 78.0;
/// The top of the captions under the rows' cards.
const CAPTION_TOP: f32 = 137.0;
const STATUS_TOP: f32 = 162.0;
const BUTTON_TOP: f32 = 194.0;
const HEIGHT: f32 = BUTTON_TOP + BUTTON_HEIGHT + DIALOG_PADDING;

/// The row of the cards given, counting the cards picked from the hand. A click on one of
/// its cards picks as many cards of that resource as its ratio, and a right click takes
/// them back.
const GIVE_ROW: ResourceRow = ResourceRow { name: "bank-give" };
/// The row of the card received.
const RECEIVE_ROW: ResourceRow = ResourceRow {
    name: "bank-receive",
};

/// Where the give row is, in dialog units.
const GIVE_AT: UiPoint = UiPoint {
    x: DIALOG_PADDING,
    y: ROW_TOP,
};

/// Whether the bank dialog is open, and what the player has picked in it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) enum BankDialog {
    #[default]
    Closed,
    Open(BankDraft),
}

/// The trade the active player is choosing, and the last one they made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BankDraft {
    /// The active player's hand, with the cards they give picked.
    give: TradeHand,
    receive: Option<Resource>,
    last: Option<BankTrade>,
}

/// A trade with the bank: `count` cards of `give` for one `receive`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BankTrade {
    give: Resource,
    count: u32,
    receive: Resource,
}

/// A click in the bank dialog: a button, a card of the hand or a card of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BankClick {
    Open,
    /// The Players tab, which leaves this dialog for the offer to the players.
    Players,
    Close,
    /// A card of the hand, to give or take back.
    Card(CardId),
    /// A card of the give row, to give exactly its ratio of its resource.
    Give(Resource),
    Receive(Resource),
    Trade,
}

impl BankClick {
    fn id(self) -> String {
        match self {
            Self::Open => BANK_OPEN.to_owned(),
            Self::Players => TRADE_OPEN.to_owned(),
            Self::Close => "catan-bank-close".to_owned(),
            Self::Card(card) => format!("catan-bank-card-{:?}-{}", card.face, card.copy),
            Self::Give(resource) => GIVE_ROW.card_id(resource),
            Self::Receive(resource) => RECEIVE_ROW.card_id(resource),
            Self::Trade => "catan-bank-trade".to_owned(),
        }
    }

    /// Every HUD element the dialog can show.
    fn all() -> impl Iterator<Item = BankClick> {
        let picks = Resource::ALL
            .into_iter()
            .flat_map(|resource| [Self::Give(resource), Self::Receive(resource)]);
        [Self::Open, Self::Players, Self::Close, Self::Trade]
            .into_iter()
            .chain(picks)
    }
}

impl BankDraft {
    fn new(state: &GameState) -> Self {
        Self {
            give: TradeHand::new(state.active_player()),
            receive: None,
            last: None,
        }
    }

    /// The cards picked from the hand to give, counted by resource.
    fn given(&self) -> ResourceCounts {
        self.give.resources()
    }

    /// Whether the picked cards mix resources, which the bank never takes.
    fn mixed(&self) -> bool {
        let given = self.given();
        let kinds = Resource::ALL
            .into_iter()
            .filter(|&resource| given.get(resource) > 0);
        kinds.count() > 1
    }

    /// Whether the chosen trade is allowed now, or why not. A trade not fully chosen yet
    /// is `None`.
    fn check(&self, state: &GameState) -> Option<Result<(), Rejection>> {
        let trade = self.trade()?;
        Some(state.check(&trade.action(state)))
    }

    /// The chosen trade, once cards of one resource are picked and the card to receive is.
    fn trade(&self) -> Option<BankTrade> {
        let given = self.given();
        let give = Resource::ALL
            .into_iter()
            .find(|&resource| given.get(resource) > 0)?;
        (!self.mixed()).then_some(BankTrade {
            give,
            count: given.get(give),
            receive: self.receive?,
        })
    }

    /// Applies a click on a card. Other clicks change nothing.
    fn edit(&mut self, state: &GameState, click: BankClick) {
        match click {
            BankClick::Card(card) => self.give.toggle(card),
            BankClick::Give(resource) => {
                let ratio = state.trade_ratios(state.active_player()).get(resource);
                self.give.pick_only(state, resource, ratio);
            }
            BankClick::Receive(resource) => self.receive = Some(resource),
            _ => {}
        }
    }

    /// Takes back the ratio of the give row card under `point`, in dialog units, which a
    /// left click on it picks.
    fn lower_at(&mut self, state: &GameState, point: UiPoint) {
        let Some(resource) = row_card_at(GIVE_AT, point) else {
            return;
        };
        let ratio = state.trade_ratios(state.active_player()).get(resource);
        for _ in 0..ratio {
            self.give.unpick(resource);
        }
    }

    /// Remembers a trade the bank made. The cards given left the hand, so the picks are
    /// dropped.
    fn traded(&mut self, trade: BankTrade) {
        self.last = Some(trade);
        self.give.clear();
    }
}

impl BankTrade {
    /// The trade `event` reports, if it is one with the bank.
    fn of(event: &Event) -> Option<Self> {
        match *event {
            Event::BankTraded {
                gave,
                count,
                received,
                ..
            } => Some(Self {
                give: gave,
                count,
                receive: received,
            }),
            _ => None,
        }
    }

    fn action(self, state: &GameState) -> Action {
        Action::trade_with_bank(state.active_player(), self.give, self.count, self.receive)
    }
}

impl BankDialog {
    /// Carries out the bank click made this frame, or the click on `card` of the hand, and
    /// returns the action it asks the game for, if any.
    pub(super) fn update(
        &mut self,
        state: &GameState,
        seat: LocalSeat,
        input: &Input,
        card: Option<CardId>,
    ) -> Option<Action> {
        if let Self::Open(draft) = self {
            if let Some(point) = lowering_at(state, input, HEIGHT) {
                draft.lower_at(state, point);
            }
        }
        let click = self.click(input, card)?;
        self.clicked(state, seat, click)
    }

    /// Follows an action the game applied with `events`.
    pub(super) fn applied(&mut self, events: &[Event]) {
        if let Self::Open(draft) = self {
            if let Some(trade) = events.iter().find_map(BankTrade::of) {
                draft.traded(trade);
            }
        }
    }

    /// The click made this frame: a HUD element, or `card` of the hand.
    fn click(&self, input: &Input, card: Option<CardId>) -> Option<BankClick> {
        let hud = BankClick::all().find(|click| input.hud_clicked(&click.id()));
        hud.or_else(|| self.card_click(card?))
    }

    /// The click on `card` of the hand, which takes only resources and only while the dialog
    /// is open.
    fn card_click(&self, card: CardId) -> Option<BankClick> {
        let picks = matches!(self, Self::Open(_)) && card.is_resource();
        picks.then_some(BankClick::Card(card))
    }

    fn clicked(&mut self, state: &GameState, seat: LocalSeat, click: BankClick) -> Option<Action> {
        match (&mut *self, click) {
            (Self::Closed, BankClick::Open) if seat.acts(state) && state.phase() == Phase::Main => {
                *self = Self::Open(BankDraft::new(state));
            }
            (Self::Open(_), BankClick::Close | BankClick::Players) => *self = Self::Closed,
            (Self::Open(draft), BankClick::Trade) => {
                return draft.trade().map(|trade| trade.action(state));
            }
            (Self::Open(draft), click) => draft.edit(state, click),
            _ => {}
        }
        None
    }

    /// The hand the open dialog picks cards from.
    pub(super) fn hand(&self, state: &GameState) -> Option<DialogHand> {
        match self {
            Self::Open(draft) if state.phase() == Phase::Main => {
                Some(DialogHand::Shown(draft.give.shown()))
            }
            Self::Open(_) | Self::Closed => None,
        }
    }

    pub(super) fn hud(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> Option<UiNodeHandle> {
        match self {
            Self::Open(draft) if state.phase() == Phase::Main => {
                Some(dialog_view(ui, viewport, state, draft))
            }
            Self::Open(_) | Self::Closed => None,
        }
    }
}

fn dialog_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    draft: &BankDraft,
) -> UiNodeHandle {
    let mut screen = trade_screen(ui, viewport, state, HEIGHT);
    let player = state.active_player();
    let title = format!("{} trades with the bank", player_label(state, player));
    dialog_title(&mut screen, state, player, &title, TITLE_RIGHT);
    trade_tabs(&mut screen, TradeTab::Bank);
    let column = ResourceRow::width(CARD_WIDTH);
    let give = [DIALOG_PADDING, HEADER_TOP, column, 20.0];
    screen.text(give, "You give", CAPTION);
    let get = [RIGHT_COLUMN, HEADER_TOP, column, 20.0];
    screen.text(get, "You get", CAPTION);
    give_row(&mut screen, state, draft);
    receive_row(&mut screen, state, draft);
    footer(&mut screen, state, draft);
    screen.root
}

/// The give row, counting the cards picked, with each resource's ratio under its card. A
/// card takes clicks while the hand holds its ratio, and a port's better ratio stands out.
fn give_row(screen: &mut Screen<'_>, state: &GameState, draft: &BankDraft) {
    let player = state.active_player();
    let ratios = state.trade_ratios(player);
    let hand = state.player(player).hand;
    let affordable = |resource| hand.get(resource) >= ratios.get(resource);
    let at = GIVE_AT;
    let cards = RowCards {
        counts: Some(draft.given()),
        takes: &affordable,
    };
    screen.resource_row(GIVE_ROW, at, CARD_WIDTH, cards);
    for resource in Resource::ALL {
        let ratio = ratios.get(resource);
        let style = if ratio < BANK_RATIO {
            CAPTION.colored(PRIMARY)
        } else {
            CAPTION
        };
        let card = ResourceRow::card_rect(at, CARD_WIDTH, resource);
        let rect = [card.min.x, CAPTION_TOP, CARD_WIDTH, 20.0];
        screen.centred_text(rect, format!("{ratio}:1"), style);
    }
}

/// The receive row, the chosen card counted once, with what the bank holds under each
/// card. A card takes clicks while the bank holds it.
fn receive_row(screen: &mut Screen<'_>, state: &GameState, draft: &BankDraft) {
    let mut chosen = ResourceCounts::default();
    if let Some(resource) = draft.receive {
        chosen.add(resource, 1);
    }
    let in_bank = |resource| state.bank().get(resource) > 0;
    let at = UiPoint::new(RIGHT_COLUMN, ROW_TOP);
    let cards = RowCards {
        counts: Some(chosen),
        takes: &in_bank,
    };
    screen.resource_row(RECEIVE_ROW, at, CARD_WIDTH, cards);
    for resource in Resource::ALL {
        let card = ResourceRow::card_rect(at, CARD_WIDTH, resource);
        let rect = [card.min.x, CAPTION_TOP, CARD_WIDTH, 20.0];
        let left = format!("{} left", state.bank().get(resource));
        screen.centred_text(rect, left, CAPTION);
    }
}

/// The status line and the Close and Trade buttons.
fn footer(screen: &mut Screen<'_>, state: &GameState, draft: &BankDraft) {
    let allowed = draft.check(state) == Some(Ok(()));
    let style = if allowed { LABEL } else { NOTE };
    let width = WIDTH - 2.0 * DIALOG_PADDING;
    let rect = [DIALOG_PADDING, STATUS_TOP, width, 24.0];
    screen.text(rect, status_message(state, draft), style);
    let trade = allowed.then(|| BankClick::Trade.id());
    let actions = [
        FooterAction::secondary("Close", Some(BankClick::Close.id())),
        FooterAction::primary("Trade", trade),
    ];
    screen.footer(WIDTH, BUTTON_TOP, &COUNT_HINTS, &actions);
}

/// What the chosen trade gives, or why it cannot be made yet. With no card picked it says
/// what the last trade gave, if any.
fn status_message(state: &GameState, draft: &BankDraft) -> String {
    if draft.mixed() {
        return "The bank takes cards of one resource at a time.".to_owned();
    }
    match (draft.check(state), draft.trade()) {
        (Some(Ok(())), Some(trade)) => trade_message("Give", trade),
        (Some(Err(rejection)), Some(trade)) => rejection_message(rejection, trade),
        _ if draft.given().total() == 0 && draft.last.is_some() => draft
            .last
            .map(|last| trade_message("Traded", last))
            .unwrap_or_default(),
        _ => "Choose the cards to give and the card to get.".to_owned(),
    }
}

fn trade_message(verb: &str, trade: BankTrade) -> String {
    format!(
        "{verb} {} {} for 1 {}.",
        trade.count,
        resource_name(trade.give),
        resource_name(trade.receive)
    )
}

fn rejection_message(rejection: Rejection, trade: BankTrade) -> String {
    let give = resource_name(trade.give);
    match rejection {
        Rejection::SameResourceTrade => "Give and get different resources.".to_owned(),
        Rejection::CannotAfford { .. } => format!(
            "You need {} {give} to trade at {}:1.",
            trade.count, trade.count
        ),
        Rejection::BankOut { resource } => {
            format!("The bank has no {} left.", resource_name(resource))
        }
        Rejection::WrongTradeRatio { ratio } => format!("The bank takes {ratio} {give}."),
        _ => "Trading with the bank is not allowed now.".to_owned(),
    }
}

#[cfg(test)]
mod tests;
