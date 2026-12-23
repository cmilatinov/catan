//! A game on its way to the table. Making its board stops this machine for a moment, so it
//! waits behind a loading screen until its models and pictures are in memory.

use std::collections::VecDeque;

use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::texture::Texture;
use calyx_engine::assets::{Asset, AssetRegistry, BackgroundLoad};
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};
use calyx_engine::utils::TypeUuid;

use super::chat::Chat;
use super::local_seat::LocalSeat;
use super::moves::Move;
use super::screens::starting;
use crate::rules::GameState;

/// The frames a game waits at least. The network sends a host's start message at the start
/// of the frame after it was given, and the loading screen has to be drawn, both before the
/// board holds this machine up.
const FEWEST_FRAMES: u32 = 2;

/// The models a game adds to the board of the menu.
const MODELS: [&str; 5] = [
    "models/settlement",
    "models/city",
    "models/road",
    "models/robber",
    "models/die",
];

/// The pictures on [`MODELS`].
const PICTURES: [&str; 8] = [
    "textures/pieces_base",
    "textures/pieces_normal",
    "textures/pieces_roughness",
    "textures/robber_base",
    "textures/die_ivory",
    "textures/die_red",
    "textures/die_normal",
    "textures/die_roughness",
];

/// The art of every card. The HUD draws a picture it has yet to load as nothing, so without
/// these the first card of a kind would show an empty frame.
const CARDS: [&str; 12] = [
    "card_forest",
    "card_wheat",
    "card_sheep",
    "card_brick",
    "card_stone",
    "card_knight",
    "card_knight_cowboy",
    "card_knight_soldier",
    "card_road_building",
    "card_year_of_plenty",
    "card_monopoly",
    "card_victory_point",
];

/// A game that begins once it [`is ready`](Self::ready).
pub(super) struct Upcoming {
    pub(super) state: GameState,
    pub(super) seat: LocalSeat,
    /// The moves the online game made since, for the board to show once it is there.
    pub(super) arrived: VecDeque<Move>,
    /// What the players already said.
    pub(super) chat: Chat,
    frames: u32,
}

impl Upcoming {
    pub(super) fn new(state: GameState, seat: LocalSeat) -> Self {
        Self {
            state,
            seat,
            arrived: VecDeque::new(),
            chat: Chat::default(),
            frames: 0,
        }
    }

    /// Whether the board can be made now. Call it once a frame.
    pub(super) fn ready(&mut self, assets: &AssetRegistry) -> bool {
        self.frames += 1;
        !load(assets) && self.frames > FEWEST_FRAMES
    }

    pub(super) fn hud(ui: &mut UiArena, viewport: UiRect) -> UiNodeHandle {
        starting(ui, viewport)
    }
}

/// Loads what a game needs in the background, so the menu stays smooth, and returns whether
/// some of it is still on its way. What fails to load is reported when the board is made.
pub(super) fn load(assets: &AssetRegistry) -> bool {
    let models = MODELS
        .iter()
        .filter(|name| is_loading::<Mesh>(assets, name));
    let pictures = PICTURES
        .iter()
        .chain(&CARDS)
        .filter(|name| is_loading::<Texture>(assets, name));
    models.count() + pictures.count() > 0
}

fn is_loading<A: Asset + TypeUuid>(assets: &AssetRegistry, name: &str) -> bool {
    assets.asset_id(name).is_some_and(|id| {
        matches!(
            assets.load_by_id_in_background::<A>(id),
            BackgroundLoad::Loading
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_loads_only_assets_there_are() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for name in MODELS.iter().chain(&PICTURES).chain(&CARDS) {
            let meta = root.join(format!("{name}.meta"));
            assert!(meta.exists(), "{name}");
        }
    }

    #[test]
    fn a_game_loads_the_art_of_every_card_before_it_starts() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let files = std::fs::read_dir(root).expect("the assets are there");
        let names = files.filter_map(|file| {
            let name = file.ok()?.file_name().into_string().ok()?;
            Some(name.strip_suffix(".png")?.to_owned())
        });
        let art: Vec<String> = names.filter(|name| name.starts_with("card_")).collect();
        assert_eq!(art.len(), CARDS.len());
        for name in art {
            assert!(CARDS.contains(&name.as_str()), "{name}");
        }
    }
}
