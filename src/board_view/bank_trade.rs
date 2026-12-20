//! The bank trade dialog: the active player gives cards at their best ratio for one card
//! of another resource.
//!
//! Each row shows a resource's ratio from [`GameState::trade_ratios`], so a port the
//! player holds shows as 3:1 or 2:1. The Trade button is enabled only while
//! [`GameState::check`] accepts the chosen trade, and the dialog stays open
//! after a trade so the player can trade again.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::game::BANK_RATIO;
use crate::rules::{Action, GameState, Phase, Rejection, Resource};

use super::screens::{dialog_title, player_label, resource_name, Screen, GOLD, INK, MUTED, PANEL};

/// The turn panel's Bank trade button, which opens the dialog during the main phase.
pub(super) const BANK_OPEN: &str = "catan-bank-open";

const WIDTH: f32 = 600.0;
const ROW_TOP: f32 = 112.0;
const ROW_HEIGHT: f32 = 42.0;
const FOOTER_TOP: f32 = ROW_TOP + ROW_HEIGHT * 5.0;
const HEIGHT: f32 = FOOTER_TOP + 136.0;

/// Whether the bank dialog is open, and what the player has picked in it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum BankDialog {
    #[default]
    Closed,
    Open(BankDraft),
}

/// The trade the active player is choosing, and the last one they made.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct BankDraft {
    give: Option<Resource>,
    receive: Option<Resource>,
    last: Option<BankTrade>,
}

/// A trade the bank accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BankTrade {
    give: Resource,
    count: u32,
    receive: Resource,
}

/// A button press in the bank dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BankClick {
    Open,
    Close,
    Give(Resource),
    Receive(Resource),
    Trade,
}

impl BankClick {
    fn id(self) -> String {
        match self {
            Self::Open => BANK_OPEN.to_owned(),
            Self::Close => "catan-bank-close".to_owned(),
            Self::Give(resource) => format!("catan-bank-give-{resource:?}"),
            Self::Receive(resource) => format!("catan-bank-receive-{resource:?}"),
            Self::Trade => "catan-bank-trade".to_owned(),
        }
    }

    /// Every click the dialog can produce.
    fn all() -> impl Iterator<Item = BankClick> {
        let picks = Resource::ALL
            .into_iter()
            .flat_map(|resource| [Self::Give(resource), Self::Receive(resource)]);
        [Self::Open, Self::Close, Self::Trade]
            .into_iter()
            .chain(picks)
    }
}

impl BankDraft {
    /// Whether the chosen trade is allowed now, or why not. A trade not fully chosen yet
    /// is `None`.
    fn check(&self, state: &GameState) -> Option<Result<(), Rejection>> {
        let trade = self.trade(state)?;
        Some(state.check(&trade.action(state)))
    }

    /// The chosen trade at the player's ratio, once both sides are picked.
    fn trade(&self, state: &GameState) -> Option<BankTrade> {
        let give = self.give?;
        let count = state.trade_ratios(state.active_player()).get(give);
        Some(BankTrade {
            give,
            count,
            receive: self.receive?,
        })
    }

    /// Makes the chosen trade if the rules accept it, and remembers it.
    fn confirm(&mut self, state: &mut GameState) {
        let Some(trade) = self.trade(state) else {
            return;
        };
        if state.apply(&trade.action(state)).is_ok() {
            self.last = Some(trade);
        }
    }
}

impl BankTrade {
    fn action(self, state: &GameState) -> Action {
        Action::trade_with_bank(state.active_player(), self.give, self.count, self.receive)
    }
}

impl BankDialog {
    /// Applies the bank button clicked this frame, if any.
    pub(super) fn update(&mut self, state: &mut GameState, input: &Input) {
        if let Some(click) = BankClick::all().find(|click| input.hud_clicked(&click.id())) {
            self.handle(state, click);
        }
    }

    fn handle(&mut self, state: &mut GameState, click: BankClick) {
        *self = match (*self, click) {
            (Self::Closed, BankClick::Open) if state.phase() == Phase::Main => {
                Self::Open(BankDraft::default())
            }
            (Self::Open(_), BankClick::Close) => Self::Closed,
            (Self::Open(draft), BankClick::Give(give)) => Self::Open(BankDraft {
                give: Some(give),
                ..draft
            }),
            (Self::Open(draft), BankClick::Receive(receive)) => Self::Open(BankDraft {
                receive: Some(receive),
                ..draft
            }),
            (Self::Open(mut draft), BankClick::Trade) => {
                draft.confirm(state);
                Self::Open(draft)
            }
            (dialog, _) => dialog,
        };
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
    let mut screen = Screen::centered(ui, viewport, WIDTH, HEIGHT);
    screen.panel([0.0, 0.0, WIDTH, HEIGHT], PANEL, 18.0);
    let player = state.active_player();
    let title = format!("{} trades with the bank", player_label(player));
    dialog_title(&mut screen, state, player, &title);
    headers(&mut screen);
    for (row, resource) in Resource::ALL.into_iter().enumerate() {
        let y = ROW_TOP + ROW_HEIGHT * row as f32;
        resource_row(&mut screen, state, draft, resource, y);
    }
    footer(&mut screen, state, draft);
    screen.root
}

fn headers(screen: &mut Screen<'_>) {
    let y = ROW_TOP - 32.0;
    screen.text([25.0, y, 110.0, 24.0], "Resource", 14.0, MUTED);
    screen.text([135.0, y, 100.0, 24.0], "Ratio", 14.0, MUTED);
    screen.text([240.0, y, 90.0, 24.0], "Your hand", 14.0, MUTED);
    screen.text([335.0, y, 80.0, 24.0], "Give", 14.0, MUTED);
    screen.text([425.0, y, 80.0, 24.0], "Receive", 14.0, MUTED);
    screen.text([520.0, y, 60.0, 24.0], "Bank", 14.0, MUTED);
}

fn resource_row(
    screen: &mut Screen<'_>,
    state: &GameState,
    draft: &BankDraft,
    resource: Resource,
    y: f32,
) {
    let ratio = state.trade_ratios(state.active_player()).get(resource);
    let hand = state.player(state.active_player()).hand.get(resource);
    let ratio_colour = if ratio < BANK_RATIO { GOLD } else { INK };
    screen.text(
        [25.0, y + 8.0, 110.0, 24.0],
        resource_name(resource),
        16.0,
        INK,
    );
    screen.text(
        [135.0, y + 8.0, 100.0, 24.0],
        ratio_label(ratio),
        16.0,
        ratio_colour,
    );
    screen.count(UiPoint::new(255.0, y), hand);
    pick(
        screen,
        UiPoint::new(335.0, y),
        "Give",
        BankClick::Give(resource),
        draft.give == Some(resource),
    );
    pick(
        screen,
        UiPoint::new(425.0, y),
        "Receive",
        BankClick::Receive(resource),
        draft.receive == Some(resource),
    );
    screen.count(UiPoint::new(530.0, y), state.bank().get(resource));
}

/// A resource's ratio, naming the port that gives it when better than the bank's.
fn ratio_label(ratio: u32) -> String {
    if ratio < BANK_RATIO {
        format!("{ratio}:1 port")
    } else {
        format!("{ratio}:1")
    }
}

fn pick(screen: &mut Screen<'_>, at: UiPoint, label: &str, click: BankClick, selected: bool) {
    screen.button([at.x, at.y, 80.0, 34.0], label, Some(&click.id()), selected);
}

fn footer(screen: &mut Screen<'_>, state: &GameState, draft: &BankDraft) {
    let status = draft.check(state);
    let allowed = status == Some(Ok(()));
    let message = match (status, draft.trade(state)) {
        (Some(Ok(())), Some(trade)) => trade_message("Give", trade),
        (Some(Err(rejection)), Some(trade)) => rejection_message(rejection, trade),
        _ => "Choose a resource to give and one to receive.".to_owned(),
    };
    let colour = if allowed { GOLD } else { MUTED };
    screen.text([25.0, FOOTER_TOP + 6.0, 550.0, 24.0], message, 15.0, colour);
    if let Some(last) = draft.last {
        let done = trade_message("Traded", last);
        screen.text([25.0, FOOTER_TOP + 34.0, 550.0, 24.0], done, 15.0, INK);
    }
    let buttons = FOOTER_TOP + 72.0;
    let close = BankClick::Close.id();
    screen.button([25.0, buttons, 180.0, 42.0], "Close", Some(&close), false);
    let trade = allowed.then(|| BankClick::Trade.id());
    screen.button(
        [395.0, buttons, 180.0, 42.0],
        "Trade",
        trade.as_deref(),
        allowed,
    );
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
        Rejection::SameResourceTrade => "Give and receive different resources.".to_owned(),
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
