//! The robber on one shared screen, whether a 7 or a knight called it.
//!
//! After a 7, the screen is handed to each player who must discard, who sees only their
//! own hand and picks the cards. It is then handed back to the active player, who clicks
//! a highlighted tile to move the robber and picks whom to steal from. A knight starts at
//! the move. Every step goes through [`GameState::apply`], so the dialogs allow only what
//! the rules accept, and the dialog follows [`Phase::Robber`] however the game entered it.

use calyx_engine::assets::material::Material;
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use calyx_engine::component::{ComponentID, ComponentTransform};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::scene::GameObject;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{
    Action, Event, GameState, HexGrid, Phase, PlanePoint, PlayerId, Resource, ResourceCounts,
    RobberStep, TileId,
};

use super::pieces::{pick_pointer, PLACE_ACTION};
use super::screens::{
    self, colour_name, dialog_title, handover, player_label, resource_name, Screen, GOLD, INK,
    MUTED, PANEL,
};
use super::{model_transform, BoardView, ViewResult, TILE_RADIUS, TILE_TOP};

const DISCARD_WIDTH: f32 = 520.0;
const ROW_TOP: f32 = 148.0;
const ROW_HEIGHT: f32 = 42.0;
const STEAL_WIDTH: f32 = 460.0;
const VICTIM_TOP: f32 = 120.0;
const VICTIM_HEIGHT: f32 = 50.0;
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
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum RobberDialog {
    /// No robber dialog: the robber is not out, or the active player picks a tile.
    #[default]
    Closed,
    /// The screen waits to be handed to `player`, who discards next.
    PassTo { player: PlayerId },
    /// `player` picks the cards to discard from their own hand.
    Discarding {
        player: PlayerId,
        cards: ResourceCounts,
    },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    More,
    Fewer,
}

/// A choice in the robber flow: a dialog button, or a tile clicked on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RobberClick {
    Reveal,
    Adjust { resource: Resource, step: Step },
    Confirm,
    Continue,
    Victim(PlayerId),
    Tile(TileId),
}

impl RobberClick {
    fn id(self) -> String {
        match self {
            Self::Reveal => "catan-robber-reveal".to_owned(),
            Self::Adjust { resource, step } => format!("catan-robber-{resource:?}-{step:?}"),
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
        let adjustments = Resource::ALL.into_iter().flat_map(|resource| {
            [Step::More, Step::Fewer].map(|step| Self::Adjust { resource, step })
        });
        fixed.into_iter().chain(victims).chain(adjustments)
    }
}

impl RobberDialog {
    /// Whether the robber flow takes all input: while the robber is out or a dialog shows.
    pub(super) fn holds_screen(&self, state: &GameState) -> bool {
        matches!(state.phase(), Phase::Robber(_)) || self.followed(state) != Self::Closed
    }

    fn handle(&mut self, state: &mut GameState, click: RobberClick) {
        self.follow(state);
        *self = match (*self, click) {
            (Self::PassTo { player }, RobberClick::Reveal) => Self::Discarding {
                player,
                cards: ResourceCounts::default(),
            },
            (Self::Discarding { player, cards }, RobberClick::Adjust { resource, step }) => {
                Self::Discarding {
                    player,
                    cards: adjusted(state, player, cards, resource, step),
                }
            }
            (Self::Discarding { player, cards }, RobberClick::Confirm) => {
                // On success `follow` hands the screen on; on rejection the dialog stays.
                if let Err(rejection) = state.apply(&Action::discard(player, cards)) {
                    eprintln!("Discard refused: {rejection:?}");
                }
                *self
            }
            (Self::PassBack | Self::Outcome(_), RobberClick::Continue) => Self::Closed,
            (Self::Closed, RobberClick::Tile(tile)) => move_robber(state, tile),
            (Self::Closed, RobberClick::Victim(victim)) => steal(state, victim),
            (dialog, _) => dialog,
        };
        self.follow(state);
    }

    /// Keeps the dialog in step with the rules' robber step.
    fn follow(&mut self, state: &GameState) {
        let active = state.active_player();
        *self = match (state.phase(), *self) {
            (
                Phase::Robber(RobberStep::Discard { player }),
                Self::PassTo { player: shown } | Self::Discarding { player: shown, .. },
            ) if shown == player => *self,
            // The active player already holds the screen after rolling.
            (Phase::Robber(RobberStep::Discard { player }), Self::Closed) if player == active => {
                Self::Discarding {
                    player,
                    cards: ResourceCounts::default(),
                }
            }
            (Phase::Robber(RobberStep::Discard { player }), _) => Self::PassTo { player },
            (Phase::Robber(_), Self::PassTo { player } | Self::Discarding { player, .. }) => {
                if player == active {
                    Self::Closed
                } else {
                    Self::PassBack
                }
            }
            (Phase::Robber(_), dialog) => dialog,
            (_, Self::PassTo { .. } | Self::Discarding { .. } | Self::PassBack) => Self::Closed,
            (_, dialog) => dialog,
        };
    }

    fn followed(&self, state: &GameState) -> Self {
        let mut dialog = *self;
        dialog.follow(state);
        dialog
    }

    /// The only hand the dialog shows: the discarding player's, and none while the screen
    /// changes hands.
    fn shown_hand(&self, state: &GameState) -> Option<PlayerId> {
        match self.followed(state) {
            Self::Discarding { player, .. } => Some(player),
            Self::Closed | Self::PassTo { .. } | Self::PassBack | Self::Outcome(_) => None,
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
            Self::Discarding { cards, .. } => self
                .shown_hand(state)
                .map(|player| discard_view(ui, viewport, state, player, &cards)),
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

/// `cards` with one `resource` more or fewer, keeping within the player's hand and the
/// number they owe.
fn adjusted(
    state: &GameState,
    player: PlayerId,
    mut cards: ResourceCounts,
    resource: Resource,
    step: Step,
) -> ResourceCounts {
    match step {
        Step::More if can_add(state, player, &cards, resource) => cards.add(resource, 1),
        Step::Fewer if cards.get(resource) > 0 => cards.remove(resource, 1),
        Step::More | Step::Fewer => {}
    }
    cards
}

fn can_add(
    state: &GameState,
    player: PlayerId,
    cards: &ResourceCounts,
    resource: Resource,
) -> bool {
    cards.get(resource) < state.player(player).hand.get(resource)
        && cards.total() < state.cards_to_discard(player)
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

fn discard_view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    cards: &ResourceCounts,
) -> UiNodeHandle {
    let owed = state.cards_to_discard(player);
    let footer = ROW_TOP + ROW_HEIGHT * Resource::ALL.len() as f32;
    let height = footer + 110.0;
    let mut screen = Screen::centered(ui, viewport, DISCARD_WIDTH, height);
    screen.panel([0.0, 0.0, DISCARD_WIDTH, height], PANEL, 18.0);
    let title = format!("{} discards {owed} cards", player_label(player));
    dialog_title(&mut screen, state, player, &title);
    let note = format!("Rolled 7 · showing the hand of {}", player_label(player));
    screen.text([25.0, 72.0, 470.0, 26.0], note, 16.0, MUTED);
    screen.text([25.0, 116.0, 120.0, 24.0], "Resource", 14.0, MUTED);
    screen.text([190.0, 116.0, 100.0, 24.0], "In hand", 14.0, MUTED);
    screen.text([330.0, 116.0, 100.0, 24.0], "Discard", 14.0, MUTED);
    let hand = state.player(player).hand;
    for (row, resource) in Resource::ALL.into_iter().enumerate() {
        let y = ROW_TOP + ROW_HEIGHT * row as f32;
        let name = resource_name(resource);
        screen.text([25.0, y + 8.0, 120.0, 24.0], name, 16.0, INK);
        screen.count(UiPoint::new(205.0, y), hand.get(resource));
        stepper(
            &mut screen,
            state,
            player,
            cards,
            resource,
            UiPoint::new(320.0, y),
        );
    }
    let chosen = format!("Chosen {} of {owed}", cards.total());
    screen.text([25.0, footer + 6.0, 470.0, 24.0], chosen, 15.0, MUTED);
    let confirm = state.check(&Action::discard(player, *cards)).is_ok();
    let id = confirm.then(|| RobberClick::Confirm.id());
    let rect = [25.0, footer + 44.0, DISCARD_WIDTH - 50.0, 42.0];
    screen.button(rect, "Discard", id.as_deref(), confirm);
    screen.root
}

fn stepper(
    screen: &mut Screen<'_>,
    state: &GameState,
    player: PlayerId,
    cards: &ResourceCounts,
    resource: Resource,
    at: UiPoint,
) {
    let click = |step| RobberClick::Adjust { resource, step };
    let fewer = (cards.get(resource) > 0).then(|| click(Step::Fewer).id());
    let more = can_add(state, player, cards, resource).then(|| click(Step::More).id());
    screen.button([at.x, at.y, 34.0, 34.0], "-", fewer.as_deref(), false);
    screen.count(UiPoint::new(at.x + 40.0, at.y), cards.get(resource));
    screen.button([at.x + 82.0, at.y, 34.0, 34.0], "+", more.as_deref(), false);
}

/// The players the active player may rob, each with their colour and card count.
fn steal_view(ui: &mut UiArena, viewport: UiRect, state: &GameState) -> UiNodeHandle {
    let victims = state.legal_steal_targets();
    let height = VICTIM_TOP + VICTIM_HEIGHT * victims.len() as f32 + 14.0;
    let mut screen = Screen::centered(ui, viewport, STEAL_WIDTH, height);
    screen.panel([0.0, 0.0, STEAL_WIDTH, height], PANEL, 18.0);
    let thief = state.active_player();
    let title = format!("{} steals a card", player_label(thief));
    dialog_title(&mut screen, state, thief, &title);
    let note = "Pick a player with a building next to the robber.";
    screen.text([25.0, 72.0, 410.0, 26.0], note, 16.0, MUTED);
    for (slot, victim) in victims.into_iter().enumerate() {
        let player = state.player(victim);
        let label = format!(
            "{} · {} · {} cards",
            player_label(victim),
            colour_name(player.colour),
            player.hand.total()
        );
        let y = VICTIM_TOP + VICTIM_HEIGHT * slot as f32;
        let id = RobberClick::Victim(victim).id();
        let swatch = screens::colour_swatch(player.colour);
        screen.panel([25.0, y + 13.0, 14.0, 14.0], swatch, 3.0);
        let rect = [49.0, y, STEAL_WIDTH - 74.0, 40.0];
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
    let mut screen = Screen::centered(ui, viewport, STEAL_WIDTH, 196.0);
    screen.panel([0.0, 0.0, STEAL_WIDTH, 196.0], PANEL, 18.0);
    dialog_title(&mut screen, state, active, &title);
    screen.text([25.0, 76.0, 410.0, 26.0], note, 16.0, GOLD);
    let id = RobberClick::Continue.id();
    screen.button([25.0, 128.0, 410.0, 42.0], "Continue", Some(&id), true);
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
        let material = view.material("robber", None, ROBBER_TINT)?;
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
            hint_material: view.material("robber_hint", None, HINT_TINT)?,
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
        let picking =
            state.phase() == Phase::Robber(RobberStep::Move) && self.dialog == RobberDialog::Closed;
        // A pick on release: on press, the release would land on the steal dialog the
        // move opens under the pointer and count as a click on it.
        let released = input.action(PLACE_ACTION).just_released();
        if !picking || !released || screens::pointer_on_hud(input) {
            return None;
        }
        let point = pick_pointer(view.scene, board, input)?;
        pick_tile(state.grid(), point).map(RobberClick::Tile)
    }
}

#[cfg(test)]
mod tests;
