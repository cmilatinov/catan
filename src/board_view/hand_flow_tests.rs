//! The hand arranged and played from with the pointer on the whole table.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};
use egui::{Key, Pos2};

use super::game_menu::RESUME;
use super::hand::{self, CardFace, CardId, HandLayout};
use super::local_seat::LocalSeat;
use super::moves::Move;

use super::bank_trade::BANK_OPEN;
use super::player_trade::TRADE_OPEN;
use super::screens::SORT_HAND;
use super::test_games::{after_setup, play_until};
use super::test_table::Table;
use super::BoardSession;
use crate::rules::{
    Action, DevelopmentCard, GameState, Knight, Phase, PlanePoint, PlayerId, Resource,
    ResourceCounts, RobberStep,
};

fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1280.0, 720.0))
}

/// A game after a roll in which every player holds a knight they may play, a monopoly card,
/// two wood, a sheep and a stone.
fn dealt_game() -> GameState {
    let mut state = play_until(after_setup(7), |state| {
        state.phase() == Phase::Main && state.turn_number() > 0
    })
    .expect("a turn after the first");
    let hand = ResourceCounts {
        wood: 2,
        sheep: 1,
        stone: 1,
        ..ResourceCounts::default()
    };
    for index in 0..state.players().len() {
        let player = PlayerId::from_index(index);
        state.clear_hand(player);
        state.deal_resources(player, &hand);
        state.deal_development_card(player, DevelopmentCard::Knight(Knight::Officer), 0);
        state.deal_development_card(player, DevelopmentCard::Monopoly, 0);
    }
    state
}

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
    table.point_at(Pos2::new(640.0, 300.0));
    table
}

fn session<R>(table: &mut Table, write: impl FnOnce(&mut BoardSession) -> R) -> R {
    table.write(|board| write(board.session.as_mut().expect("a game on the table")))
}

fn layout(table: &mut Table) -> HandLayout {
    let shown = session(table, |session| session.hand_on_screen(viewport()));
    shown.expect("a hand on the screen").layout
}

/// The kinds of the cards from left to right.
fn faces(table: &mut Table) -> Vec<CardFace> {
    let cards = layout(table).cards;
    cards.iter().map(|card| card.id.face).collect()
}

/// A spot on the card at `index` that no other card covers.
fn on_card(table: &mut Table, index: usize) -> Pos2 {
    let slot = layout(table).cards[index].slot;
    Pos2::new(slot.min.x + 14.0, hand::centre(slot).y)
}

/// Drags the card at `from` onto the place of the card at `to` and drops it.
fn move_card(table: &mut Table, from: usize, to: usize) {
    let target = hand::centre(layout(table).cards[to].slot);
    let target = Pos2::new(target.x, target.y);
    let grab = on_card(table, from);
    table.drag(grab, target);
    table.let_go_at(target);
}

const KNIGHT: CardFace = CardFace::Development(DevelopmentCard::Knight(Knight::Officer));
const MONOPOLY: CardFace = CardFace::Development(DevelopmentCard::Monopoly);
const WOOD: CardFace = CardFace::Resource(Resource::Wood);
const SHEEP: CardFace = CardFace::Resource(Resource::Sheep);
const STONE: CardFace = CardFace::Resource(Resource::Stone);

#[test]
fn dragging_a_card_sideways_moves_it_and_opens_a_space_on_the_way() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    let start = [KNIGHT, MONOPOLY, WOOD, WOOD, SHEEP, STONE];
    assert_eq!(faces(&mut table), start);
    let rested = layout(&mut table);
    let target = hand::centre(rested.cards[2].slot);
    let target = Pos2::new(target.x, target.y);
    let grab = on_card(&mut table, 5);
    table.drag(grab, target);

    let open = layout(&mut table);
    let held: Vec<CardId> = open
        .cards
        .iter()
        .filter(|card| card.held)
        .map(|card| card.id)
        .collect();
    assert_eq!(held, [rested.cards[5].id]);
    assert_eq!(
        open.cards[2].slot, rested.cards[3].slot,
        "the wood makes room"
    );
    assert!(open.cards[1].rect.min.x < rested.cards[1].rect.min.x);

    table.let_go_at(target);
    let arranged = [KNIGHT, MONOPOLY, STONE, WOOD, WOOD, SHEEP];
    assert_eq!(faces(&mut table), arranged);
    assert!(layout(&mut table).cards.iter().all(|card| !card.held));
    assert_eq!(table.game().unwrap().phase(), Phase::Main, "nothing played");
}

#[test]
fn the_sort_button_puts_an_arranged_hand_back_in_order() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    let sorted = faces(&mut table);
    move_card(&mut table, 5, 2);
    move_card(&mut table, 0, 1);
    assert_ne!(faces(&mut table), sorted);
    table.click(SORT_HAND);
    assert_eq!(faces(&mut table), sorted);
}

#[test]
fn a_moved_view_keeps_the_table_under_the_pointer() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    let middle = PlanePoint::new(0.0, 0.0);
    let before = table.on_screen(middle);
    let drag = egui::vec2(90.0, 60.0);
    table.pan_view(drag);
    let moved = table.on_screen(middle) - before;
    assert!((moved - drag).length() < 20.0, "{moved:?} after {drag:?}");
}

#[test]
fn development_cards_are_arranged_among_themselves() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    move_card(&mut table, 0, 4);
    let arranged = [MONOPOLY, KNIGHT, WOOD, WOOD, SHEEP, STONE];
    assert_eq!(faces(&mut table), arranged);
}

#[test]
fn a_knight_dragged_up_plays_and_a_resource_dragged_up_lands_back_in_the_hand() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    move_card(&mut table, 5, 2);
    let stone = on_card(&mut table, 2);
    let up = Pos2::new(640.0, 300.0);
    table.drag(stone, up);
    table.let_go_at(up);
    assert_eq!(table.game().unwrap().phase(), Phase::Main);
    assert_eq!(faces(&mut table).len(), 6);

    move_card(&mut table, 1, 0);
    let before = faces(&mut table);
    assert_eq!(before[1], KNIGHT);
    let knight = on_card(&mut table, 1);
    table.drag(knight, up);
    let closed = layout(&mut table).cards;
    let gap = closed[1].slot.min.x - closed[0].slot.max.x;
    assert!(
        gap > 0.0,
        "the hand closed up and only the groups are apart"
    );
    table.let_go_at(up);
    let phase = table.game().unwrap().phase();
    assert_eq!(phase, Phase::Robber(RobberStep::Move));
    let mut left = before;
    left.remove(1);
    assert_eq!(faces(&mut table), left, "the rest keep their order");
}

#[test]
fn a_knight_held_over_the_table_returns_to_the_hand_under_the_game_menu() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    let knight = faces(&mut table).iter().position(|&face| face == KNIGHT);
    let knight = on_card(&mut table, knight.expect("a knight in the hand"));
    let up = Pos2::new(640.0, 300.0);
    table.drag(knight, up);
    table.press_key(Key::Escape);
    table.let_go_at(up);
    table.click(RESUME);
    assert_eq!(table.game().unwrap().phase(), Phase::Main);
    assert_eq!(faces(&mut table).len(), 6);
}

#[test]
fn the_copy_dragged_up_is_the_one_that_leaves_even_when_the_host_answers_later() {
    for later in [false, true] {
        let mut state = dealt_game();
        let player = state.active_player();
        state.deal_development_card(player, DevelopmentCard::Knight(Knight::Officer), 0);
        let mut table = table_of(state, LocalSeat::HotSeat);
        if later {
            session(&mut table, |session| {
                session.seat = LocalSeat::Fixed(player)
            });
            table.step();
        }
        let start = [KNIGHT, KNIGHT, MONOPOLY, WOOD, WOOD, SHEEP, STONE];
        assert_eq!(faces(&mut table), start);
        move_card(&mut table, 1, 2);
        let split = [KNIGHT, MONOPOLY, KNIGHT, WOOD, WOOD, SHEEP, STONE];
        assert_eq!(faces(&mut table), split);

        let up = Pos2::new(640.0, 300.0);
        let grab = on_card(&mut table, 2);
        table.drag(grab, up);
        table.let_go_at(up);
        if later {
            assert_eq!(faces(&mut table), split, "it waits in the hand");
            session(&mut table, |session| {
                let play = Action::play_knight(player, Knight::Officer);
                session.arrived.push_back(Move::from(play));
            });
            table.step();
        }
        let left = [KNIGHT, MONOPOLY, WOOD, WOOD, SHEEP, STONE];
        assert_eq!(faces(&mut table), left, "host answers later: {later}");
        let revealed = session(&mut table, |session| {
            session.played.shown().and_then(|reveal| reveal.from)
        });
        assert!(revealed.is_some(), "the reveal starts from the hand");
        assert_eq!(
            session(&mut table, |session| session.hand.drawn().len()),
            left.len(),
            "the played card is drawn only by the reveal"
        );
    }
}

#[test]
fn every_player_of_a_shared_screen_finds_their_own_order_again() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    move_card(&mut table, 5, 2);
    let first = table.game().unwrap().active_player();
    let arranged = faces(&mut table);
    let pass = |table: &mut Table, player: PlayerId| {
        // Hand the screen over as the turns do, without playing them out.
        session(table, |session| session.seat = LocalSeat::Fixed(player));
        table.step();
    };
    let next = PlayerId::from_index((first.index() + 1) % 3);
    pass(&mut table, next);
    assert_ne!(faces(&mut table), arranged);
    pass(&mut table, first);
    assert_eq!(faces(&mut table), arranged);
}

#[test]
fn a_hand_is_arranged_on_another_players_turn_and_keeps_its_order_as_it_changes() {
    let state = dealt_game();
    let watcher = PlayerId::from_index((state.active_player().index() + 1) % 3);
    let mut table = table_of(state, LocalSeat::Fixed(watcher));
    move_card(&mut table, 5, 2);
    assert_eq!(
        faces(&mut table),
        [KNIGHT, MONOPOLY, STONE, WOOD, WOOD, SHEEP]
    );
    session(&mut table, |session| {
        let gained = ResourceCounts {
            stone: 1,
            brick: 1,
            ..ResourceCounts::default()
        };
        session.state.deal_resources(watcher, &gained);
    });
    table.step();
    let brick = CardFace::Resource(Resource::Brick);
    let grown = [KNIGHT, MONOPOLY, STONE, STONE, WOOD, WOOD, SHEEP, brick];
    assert_eq!(faces(&mut table), grown);
    let requests = session(&mut table, |session| session.requests.len());
    assert_eq!(requests, 0, "nothing goes to the host");
}

#[test]
fn a_trade_picks_by_clicks_and_arranges_by_drags() {
    let mut table = table_of(dealt_game(), LocalSeat::HotSeat);
    table.click(TRADE_OPEN);
    table.click(BANK_OPEN);
    table.point_at(Pos2::new(640.0, 60.0));
    let selected = |table: &mut Table| -> Vec<CardFace> {
        let cards = layout(table).cards;
        let selected = cards.iter().filter(|card| card.selected);
        selected.map(|card| card.id.face).collect()
    };
    let sheep = on_card(&mut table, 4);
    table.press_at(sheep);
    assert_eq!(selected(&mut table), [SHEEP]);
    table.point_at(Pos2::new(640.0, 60.0));
    move_card(&mut table, 4, 2);
    assert_eq!(selected(&mut table), [SHEEP], "a drag picks nothing");
    let order = faces(&mut table);
    assert_eq!(order[..4], [KNIGHT, MONOPOLY, SHEEP, WOOD]);
    let sheep = on_card(&mut table, 2);
    table.press_at(sheep);
    assert!(selected(&mut table).is_empty());
    let knight = on_card(&mut table, 0);
    table.press_at(knight);
    assert!(selected(&mut table).is_empty(), "only resources are given");
}
