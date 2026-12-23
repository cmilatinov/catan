//! Development cards played on the whole table.

use egui::Pos2;

use super::tests::full_hand;
use super::*;
use crate::board_view::local_seat::LocalSeat;
use crate::board_view::screens::CLOSE_GAME;
use crate::board_view::test_table::Table;
use crate::board_view::upcoming::Upcoming;
use crate::board_view::BoardSession;
use crate::rules::{Action, GameState, Knight, Phase, Resource, RobberStep};

/// A table on which `state` is played at `seat`.
fn table_of(state: GameState, seat: LocalSeat) -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    session(&mut table, |session| {
        session.state = state;
        session.seat = seat;
    });
    table.step();
    table
}

fn session<R>(table: &mut Table, write: impl FnOnce(&mut BoardSession) -> R) -> R {
    table.write(|board| write(board.session.as_mut().expect("a game on the table")))
}

/// Has `action` arrive at `table`, as it does on every machine once the game made it.
fn arrive(table: &mut Table, action: Action) {
    session(table, |session| session.arrived.push_back(action.into()));
    table.step();
}

fn shown(table: &Table) -> Option<Play> {
    table.read(|board| {
        let session = board.session.as_ref()?;
        session.played.shown().map(|reveal| reveal.play)
    })
}

/// Steps until the card on the screen rests.
fn step_to_rest(table: &mut Table) {
    let resting = |table: &Table| {
        table.read(|board| {
            let session = board.session.as_ref().expect("a game on the table");
            let reveal = session.played.shown().expect("a card on the screen");
            reveal.stage == Stage::Resting
        })
    };
    while !resting(table) {
        table.step();
    }
}

fn says(table: &Table, line: &str) -> bool {
    table.texts().iter().any(|text| text == line)
}

#[test]
fn the_caption_names_the_player_and_says_you_on_their_own_screen() {
    let state = full_hand();
    let player = state.active_player();
    let name = state.player(player).name.clone();
    let other = (0..state.players().len())
        .map(PlayerId::from_index)
        .find(|&other| other != player)
        .expect("another player");
    let theirs = format!("{name} played Knight");
    for (seat, line) in [
        (LocalSeat::HotSeat, theirs.as_str()),
        (LocalSeat::Fixed(other), theirs.as_str()),
        (LocalSeat::Fixed(player), "You played Knight"),
    ] {
        let mut table = table_of(state.clone(), seat);
        arrive(&mut table, Action::play_knight(player, Knight::Officer));
        assert!(says(&table, line), "{seat:?}");
    }
}

/// A player who rejoins takes over the game as it is now.
#[test]
fn a_play_before_the_game_was_taken_over_does_not_show() {
    let mut state = full_hand();
    let player = state.active_player();
    let play = Action::play_road_building(player);
    state.apply(&play).expect("a legal play");
    let mut table = Table::with_models();
    table.write(|board| {
        board.upcoming = Some(Upcoming::new(state, LocalSeat::Fixed(player)));
    });
    table.step_until_the_game();
    for _ in 0..10 {
        table.step();
        assert_eq!(shown(&table), None);
    }
}

#[test]
fn a_card_played_from_the_hand_on_the_screen_is_the_one_that_shows() {
    let state = full_hand();
    let player = state.active_player();
    let mut table = table_of(state, LocalSeat::HotSeat);
    let drawn = session(&mut table, |session| session.hand.drawn().len());
    arrive(&mut table, Action::play_knight(player, Knight::Officer));
    session(&mut table, |session| {
        let reveal = session.played.shown().expect("the knight");
        assert!(reveal.from.is_some());
        // It is drawn once, not also as a card that leaves the hand.
        assert_eq!(session.hand.drawn().len(), drawn - 1);
    });
}

#[test]
fn the_robber_moves_under_the_card_that_brought_it() {
    let state = full_hand();
    let player = state.active_player();
    let mut table = table_of(state, LocalSeat::HotSeat);
    arrive(&mut table, Action::play_knight(player, Knight::Officer));
    step_to_rest(&mut table);
    let viewport = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1280.0, 720.0));
    let card = rest_rect(viewport);
    let game = table.game().expect("a game on the table");
    let under: Pos2 = game
        .legal_robber_tiles()
        .into_iter()
        .map(|tile| {
            let centre = game.grid().tile_position(tile, super::super::TILE_RADIUS);
            table.on_screen(centre)
        })
        .find(|at| card.contains(UiPoint::new(at.x, at.y)))
        .expect("a tile under the card");
    table.press_at(under);
    let moved = table.game().expect("a game on the table");
    assert_ne!(moved.phase(), Phase::Robber(RobberStep::Move));
    assert!(shown(&table).is_some(), "the card still shows");
}

#[test]
fn the_monopoly_result_takes_its_click_while_the_card_shows() {
    let state = full_hand();
    let player = state.active_player();
    let mut table = table_of(state, LocalSeat::HotSeat);
    session(&mut table, |session| {
        session
            .development
            .start(&session.state, DevelopmentCard::Monopoly)
    });
    table.step();
    arrive(&mut table, Action::play_monopoly(player, Resource::Wood));
    step_to_rest(&mut table);
    table.click("catan-development-close");
    assert!(!session(&mut table, |session| session
        .development
        .is_open()));
    assert!(shown(&table).is_some(), "the card still shows");
}

#[test]
fn the_knight_that_wins_the_game_shows_with_the_win_screen() {
    let mut state = full_hand();
    let player = state.active_player();
    for _ in 0..8 {
        state.deal_development_card(player, DevelopmentCard::VictoryPoint, 0);
    }
    let mut table = table_of(state, LocalSeat::HotSeat);
    arrive(&mut table, Action::play_knight(player, Knight::Officer));
    let game = table.game().expect("a game on the table");
    assert_eq!(game.phase(), Phase::GameOver { winner: player });
    assert!(table.centre_of(CLOSE_GAME).is_some());
    let name = game.player(player).name.clone();
    assert!(says(&table, &format!("{name} played Knight")));
    while shown(&table).is_some() {
        table.step();
    }
    assert!(!says(&table, &format!("{name} played Knight")));
    table.click(CLOSE_GAME);
    assert!(table.game().is_none());
}
