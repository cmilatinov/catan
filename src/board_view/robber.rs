//! The robber on one shared screen, whether a 7 or a knight called it.
//!
//! After a 7, the screen is handed to each player who must discard, who sees only their
//! own hand and clicks the cards to discard in it. It is then handed back to the active
//! player, who clicks a highlighted tile to move the robber and picks whom to steal from.
//! A knight starts at the move. Every step goes through [`GameState::apply`], so the
//! dialogs allow only what the rules accept, and the dialog follows [`Phase::Robber`]
//! however the game entered it.

use calyx_engine::assets::material::Material;
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use calyx_engine::component::{ComponentID, ComponentTransform};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::scene::GameObject;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use crate::rules::{
    Action, Event, GameState, HexGrid, Phase, PlanePoint, PlayerId, Resource, RobberStep, TileId,
};

use super::hand::CardId;
use super::pieces::{pick_pointer, PLACE_ACTION};
use super::screens::{
    self, dialog_title, handover, player_label, resource_name, HudPointer, Screen, BUTTON_HEIGHT,
    DIALOG_PADDING,
};
use super::style::LABEL;
use super::{model_transform, BoardView, Finish, ViewResult, TILE_RADIUS, TILE_TOP};

mod discard;
use discard::{DiscardHand, PICKED_ROW};

const STEAL_WIDTH: f32 = 320.0;
const VICTIM_TOP: f32 = 54.0;
const VICTIM_STEP: f32 = 44.0;
const VICTIM_SWATCH: f32 = 12.0;
const OUTCOME_HEIGHT: f32 = 140.0;
/// How far from a tile's centre a click still picks the tile.
const TILE_PICK_RADIUS: f32 = TILE_RADIUS * 0.85;
const ROBBER_SCALE: f32 = TILE_RADIUS * 0.009;
/// The robber stands beside a number token rather than on it.
const ROBBER_TOKEN_OFFSET: f32 = TILE_RADIUS * 0.45;
/// The highlight disc around the number token of a tile the robber may move to.
const HINT_RADIUS: f32 = TILE_RADIUS * 0.52;
const HINT_HALF_HEIGHT: f32 = TILE_RADIUS * 0.01;
const HINT_TINT: [f32; 4] = [1.0, 0.62, 0.06, 1.0];
const ROBBER_TINT: [f32; 4] = [0.038, 0.052, 0.076, 1.0];

/// Who the robber dialogs are shown to. The robber step itself lives in the rules'
/// [`Phase::Robber`]; this only tracks the hand-overs and the choices being made.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) enum RobberDialog {
    /// No robber dialog: the robber is not out, or the active player picks a tile.
    #[default]
    Closed,
    /// The screen waits to be handed to `player`, who discards next.
    PassTo { player: PlayerId },
    /// A player picks the cards to discard from their own hand.
    Discarding(DiscardHand),
    /// Every discard is in and the screen waits to be handed back to the active player.
    PassBack,
    /// What the robber did, until the active player continues the turn.
    Outcome(RobberOutcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RobberOutcome {
    Stole {
        thief: PlayerId,
        victim: PlayerId,
        resource: Resource,
    },
    /// The robber moved to a tile where nobody can be robbed.
    NothingToSteal,
}

/// A choice in the robber flow: a dialog button, a card of the discarding hand, or a tile
/// clicked on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RobberClick {
    Reveal,
    /// A card of the discarding player's hand, to pick or drop.
    Card(CardId),
    /// A card of the picked row, to pick one more of its resource.
    Pick(Resource),
    Confirm,
    Continue,
    Victim(PlayerId),
    Tile(TileId),
}

impl RobberClick {
    fn id(self) -> String {
        match self {
            Self::Reveal => "catan-robber-reveal".to_owned(),
            Self::Card(card) => format!("catan-robber-card-{:?}-{}", card.face, card.copy),
            Self::Pick(resource) => PICKED_ROW.card_id(resource),
            Self::Confirm => "catan-robber-confirm".to_owned(),
            Self::Continue => "catan-robber-continue".to_owned(),
            Self::Victim(player) => format!("catan-robber-victim-{}", player.0),
            Self::Tile(tile) => format!("catan-robber-tile-{}", tile.0),
        }
    }

    /// Every button the dialogs can show in a game of `players` players.
    fn buttons(players: usize) -> impl Iterator<Item = RobberClick> {
        let fixed = [Self::Reveal, Self::Confirm, Self::Continue];
        let victims = (0..players).map(|seat| Self::Victim(PlayerId::from_index(seat)));
        fixed.into_iter().chain(victims)
    }
}

impl RobberDialog {
    /// Whether the robber flow takes all input: while the robber is out or a dialog shows.
    pub(super) fn holds_screen(&self, state: &GameState) -> bool {
        matches!(state.phase(), Phase::Robber(_)) || self.followed(state) != Self::Closed
    }

    fn handle(&mut self, state: &mut GameState, click: RobberClick) {
        self.follow(state);
        *self = match (std::mem::take(self), click) {
            (Self::PassTo { player }, RobberClick::Reveal) => {
                Self::Discarding(DiscardHand::new(state, player))
            }
            (Self::Discarding(hand), click) => Self::Discarding(discard_click(state, hand, click)),
            (Self::PassBack | Self::Outcome(_), RobberClick::Continue) => Self::Closed,
            (Self::Closed, RobberClick::Tile(tile)) => move_robber(state, tile),
            (Self::Closed, RobberClick::Victim(victim)) => steal(state, victim),
            (dialog, _) => dialog,
        };
        self.follow(state);
    }

    /// Keeps the dialog in step with the rules' robber step.
    fn follow(&mut self, state: &GameState) {
        *self = std::mem::take(self).following(state);
    }

    fn following(self, state: &GameState) -> Self {
        let active = state.active_player();
        match state.phase() {
            Phase::Robber(RobberStep::Discard) => match state.discarding_players().first() {
                Some(&player) => self.toward_discard(state, player),
                None => self,
            },
            Phase::Robber(_) => match self.discarder() {
                Some(player) if player == active => Self::Closed,
                Some(_) => Self::PassBack,
                None => self,
            },
            _ => match self {
                Self::PassTo { .. } | Self::Discarding(_) | Self::PassBack => Self::Closed,
                dialog => dialog,
            },
        }
    }

    /// The dialog once the rules wait on `player`'s discard.
    fn toward_discard(self, state: &GameState, player: PlayerId) -> Self {
        match self.discarder() {
            Some(shown) if shown == player => self,
            // The active player already holds the screen after rolling.
            None if self == Self::Closed && player == state.active_player() => {
                Self::Discarding(DiscardHand::new(state, player))
            }
            _ => Self::PassTo { player },
        }
    }

    /// The player the screen is handed to or who discards, during the discards.
    fn discarder(&self) -> Option<PlayerId> {
        match self {
            Self::PassTo { player } => Some(*player),
            Self::Discarding(hand) => Some(hand.player),
            Self::Closed | Self::PassBack | Self::Outcome(_) => None,
        }
    }

    fn followed(&self, state: &GameState) -> Self {
        self.clone().following(state)
    }

    /// The only hand the dialog shows: the discarding player's, and none while the screen
    /// changes hands.
    #[cfg(test)]
    fn shown_hand(&self, state: &GameState) -> Option<PlayerId> {
        match self.followed(state) {
            Self::Discarding(hand) => Some(hand.player),
            Self::Closed | Self::PassTo { .. } | Self::PassBack | Self::Outcome(_) => None,
        }
    }

    /// Follows the pointer over the discarding hand.
    fn hover(&mut self, state: &GameState, pointer: Option<&HudPointer>) {
        if let Self::Discarding(hand) = self {
            hand.hover(state, pointer);
        }
    }

    /// The card of the discarding hand under `pointer`, as a click.
    fn card_click(&self, state: &GameState, pointer: &HudPointer) -> Option<RobberClick> {
        match self {
            Self::Discarding(hand) => hand.card_click(state, pointer),
            _ => None,
        }
    }

    pub(super) fn hud(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> Option<UiNodeHandle> {
        match self.followed(state) {
            Self::Closed => match state.phase() {
                Phase::Robber(RobberStep::Steal { .. }) => Some(steal_view(ui, viewport, state)),
                _ => None,
            },
            Self::PassTo { player } => {
                let note = format!(
                    "{} holds too many cards and discards {}.",
                    player_label(player),
                    state.cards_to_discard(player)
                );
                Some(handover(
                    ui,
                    viewport,
                    state,
                    player,
                    &note,
                    &RobberClick::Reveal.id(),
                ))
            }
            Self::Discarding(hand) => Some(hand.view(ui, viewport, state)),
            Self::PassBack => Some(handover(
                ui,
                viewport,
                state,
                state.active_player(),
                "Every discard is in. The robber moves next.",
                &RobberClick::Continue.id(),
            )),
            Self::Outcome(outcome) => Some(outcome_view(ui, viewport, state, outcome)),
        }
    }
}

/// `hand` after a click during its discard. A confirm that the rules accept moves the
/// robber step on, and `follow` hands the screen on; otherwise the dialog stays.
fn discard_click(state: &mut GameState, mut hand: DiscardHand, click: RobberClick) -> DiscardHand {
    match click {
        RobberClick::Card(card) => hand.toggle(card),
        RobberClick::Pick(resource) => hand.pick(state, resource),
        RobberClick::Confirm => hand.confirm(state),
        _ => {}
    }
    hand
}

fn move_robber(state: &mut GameState, tile: TileId) -> RobberDialog {
    let action = Action::move_robber(state.active_player(), tile);
    match state.apply(&action) {
        Ok(events) if events.contains(&Event::NothingToSteal { tile }) => {
            RobberDialog::Outcome(RobberOutcome::NothingToSteal)
        }
        Ok(_) | Err(_) => RobberDialog::Closed,
    }
}

fn steal(state: &mut GameState, victim: PlayerId) -> RobberDialog {
    let action = Action::steal(state.active_player(), victim);
    let stolen = state.apply(&action).ok().and_then(|events| {
        events.into_iter().find_map(|event| match event {
            Event::CardStolen {
                thief,
                victim,
                resource,
            } => Some(RobberOutcome::Stole {
                thief,
                victim,
                resource,
            }),
            _ => None,
        })
    });
    stolen.map_or(RobberDialog::Closed, RobberDialog::Outcome)
}

/// The tile under `point`, if `point` is well inside one.
fn pick_tile(grid: &HexGrid, point: PlanePoint) -> Option<TileId> {
    let tile = grid.nearest_tile(point, TILE_RADIUS);
    let centre = grid.tile_position(tile, TILE_RADIUS);
    (centre.distance_squared(point) <= TILE_PICK_RADIUS.powi(2)).then_some(tile)
}

/// The players the active player may rob, each with their colour and card count.
fn steal_view(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let victims = state.legal_steal_targets();
    let height = VICTIM_TOP + VICTIM_STEP * victims.len() as f32 + 12.0;
    let mut screen = Screen::centered(ui, viewport, STEAL_WIDTH, height);
    screen.frame(STEAL_WIDTH, height);
    let thief = state.active_player();
    dialog_title(&mut screen, state, thief, "Steal a card from");
    for (slot, victim) in victims.into_iter().enumerate() {
        let player = state.player(victim);
        let label = format!("{} · {} cards", player_label(victim), player.hand.total());
        let y = VICTIM_TOP + VICTIM_STEP * slot as f32;
        let id = RobberClick::Victim(victim).id();
        let swatch_top = y + (BUTTON_HEIGHT - VICTIM_SWATCH) * 0.5;
        let swatch = [DIALOG_PADDING, swatch_top, VICTIM_SWATCH, VICTIM_SWATCH];
        screen.panel(swatch, screens::colour_swatch(player.colour));
        let left = DIALOG_PADDING + VICTIM_SWATCH + 10.0;
        let rect = [left, y, STEAL_WIDTH - DIALOG_PADDING - left, BUTTON_HEIGHT];
        screen.button(rect, &label, Some(&id), false);
    }
    screen.root
}

fn outcome_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    outcome: RobberOutcome,
) -> UiNodeHandle {
    let active = state.active_player();
    let (title, note) = match outcome {
        RobberOutcome::Stole {
            thief,
            victim,
            resource,
        } => (
            format!("{} stole a card", player_label(thief)),
            format!(
                "Took 1 {} from {}.",
                resource_name(resource),
                player_label(victim)
            ),
        ),
        RobberOutcome::NothingToSteal => (
            "The robber moved".to_owned(),
            "Nobody next to that tile can be robbed.".to_owned(),
        ),
    };
    let mut screen = Screen::centered(ui, viewport, STEAL_WIDTH, OUTCOME_HEIGHT);
    screen.frame(STEAL_WIDTH, OUTCOME_HEIGHT);
    dialog_title(&mut screen, state, active, &title);
    let width = STEAL_WIDTH - 2.0 * DIALOG_PADDING;
    screen.text([DIALOG_PADDING, 48.0, width, 24.0], note, LABEL);
    let id = RobberClick::Continue.id();
    let rect = [DIALOG_PADDING, 84.0, width, BUTTON_HEIGHT];
    screen.button(rect, "Continue", Some(&id), true);
    screen.root
}

/// The robber model and, during the move, the highlights on the tiles it may move to.
pub(super) struct RobberBoard {
    model: GameObject,
    tile: TileId,
    hint_mesh: AssetRef<Mesh>,
    hint_material: AssetRef<Material>,
    hints: Option<GameObject>,
}

impl RobberBoard {
    fn new(view: &mut BoardView<'_>, state: &GameState) -> ViewResult<Self> {
        let assets = view.registries.assets();
        let mesh: AssetRef<Mesh> = Some(assets.load("models/robber")?).into();
        let hint_mesh = Some(assets.cylinder()?).into();
        let material = view.material("robber", None, ROBBER_TINT, Finish::Sheen)?;
        let tile = state.board().robber;
        let model = view.place(
            mesh,
            "Robber".into(),
            robber_transform(state, tile),
            material,
        );
        Ok(Self {
            model,
            tile,
            hint_mesh,
            hint_material: view.material("robber_hint", None, HINT_TINT, Finish::Matte)?,
            hints: None,
        })
    }

    /// Moves the model to the robber's tile and shows the highlights while it moves.
    fn sync(&mut self, view: &mut BoardView<'_>, state: &GameState) {
        let tile = state.board().robber;
        if tile != self.tile {
            let transform = robber_transform(state, tile);
            view.scene
                .write_component::<ComponentTransform, _>(self.model, |component| {
                    component.transform = transform;
                });
            self.tile = tile;
        }
        let moving = state.phase() == Phase::Robber(RobberStep::Move);
        if moving != self.hints.is_some() {
            self.refresh_hints(view, state, moving);
        }
    }

    fn refresh_hints(&mut self, view: &mut BoardView<'_>, state: &GameState, show: bool) {
        if let Some(previous) = self.hints.take() {
            view.scene.delete(previous);
        }
        if !show {
            return;
        }
        let root = view.scene.create(
            Some(ComponentID {
                name: "Robber choices".into(),
                ..Default::default()
            }),
            Some(view.root),
        );
        let mut hints = BoardView {
            scene: view.scene,
            registries: view.registries,
            root,
        };
        for tile in state.legal_robber_tiles() {
            hints.place(
                self.hint_mesh.clone(),
                format!("Legal robber tile {}", tile.index() + 1),
                hint_transform(state.grid(), tile),
                self.hint_material.clone(),
            );
        }
        self.hints = Some(root);
    }
}

/// The robber on `tile`: at the centre of a tile without a number token, beside the token
/// otherwise.
fn robber_transform(state: &GameState, tile: TileId) -> Transform {
    let mut at = state.grid().tile_position(tile, TILE_RADIUS);
    if state.board().tile(tile).token.is_some() {
        at.x += ROBBER_TOKEN_OFFSET;
    }
    model_transform(at, TILE_TOP, ROBBER_SCALE)
}

/// A thin disc under the number token, wider than the token so it shows as a ring.
fn hint_transform(grid: &HexGrid, tile: TileId) -> Transform {
    let mut transform = model_transform(grid.tile_position(tile, TILE_RADIUS), TILE_TOP, 1.0);
    transform.scale.x = HINT_RADIUS;
    transform.scale.y = HINT_HALF_HEIGHT;
    transform.scale.z = HINT_RADIUS;
    transform.position.y += HINT_HALF_HEIGHT;
    transform
}

/// The robber flow of one game: its dialogs and its pieces on the board.
pub(super) struct RobberFlow {
    dialog: RobberDialog,
    board: RobberBoard,
}

impl RobberFlow {
    pub(super) fn new(view: &mut BoardView<'_>, state: &GameState) -> ViewResult<Self> {
        Ok(Self {
            dialog: RobberDialog::Closed,
            board: RobberBoard::new(view, state)?,
        })
    }

    pub(super) fn dialog(&self) -> &RobberDialog {
        &self.dialog
    }

    /// Applies this frame's robber button or tile click, keeps the board in step, and
    /// returns whether the robber flow holds the screen, so no other input applies.
    pub(super) fn update(
        &mut self,
        view: &mut BoardView<'_>,
        state: &mut GameState,
        board: GameObject,
        input: &Input,
    ) -> bool {
        self.dialog.follow(state);
        let pointer = HudPointer::of(input);
        self.dialog.hover(state, pointer.as_ref());
        if let Some(click) = self.click(view, state, board, input) {
            self.dialog.handle(state, click);
        }
        self.board.sync(view, state);
        self.dialog.holds_screen(state)
    }

    fn click(
        &self,
        view: &BoardView<'_>,
        state: &GameState,
        board: GameObject,
        input: &Input,
    ) -> Option<RobberClick> {
        let button = RobberClick::buttons(state.players().len())
            .find(|click| input.hud_clicked(&click.id()));
        if button.is_some() {
            return button;
        }
        if let Some(resource) = PICKED_ROW.clicked(input) {
            return Some(RobberClick::Pick(resource));
        }
        if input.action(PLACE_ACTION).just_pressed() {
            let card =
                HudPointer::of(input).and_then(|pointer| self.dialog.card_click(state, &pointer));
            if card.is_some() {
                return card;
            }
        }
        let picking =
            state.phase() == Phase::Robber(RobberStep::Move) && self.dialog == RobberDialog::Closed;
        // A pick on release: on press, the release would land on the steal dialog the
        // move opens under the pointer and count as a click on it.
        let released = input.action(PLACE_ACTION).just_released();
        if !picking || !released || screens::pointer_on_hud(input, state) {
            return None;
        }
        let point = pick_pointer(view.scene, board, input)?;
        pick_tile(state.grid(), point).map(RobberClick::Tile)
    }
}

#[cfg(test)]
mod tests;
