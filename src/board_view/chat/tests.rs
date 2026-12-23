use super::*;
use crate::board_view::local_seat::LocalSeat;
use crate::board_view::test_games::after_setup;
use crate::rules::{Dice, Event, Resource, TileId};

const FIRST: PlayerId = PlayerId(0);
const SECOND: PlayerId = PlayerId(1);
const THIRD: PlayerId = PlayerId(2);

fn texts(seat: LocalSeat, events: &[Event]) -> Vec<String> {
    let entries = describe(&after_setup(7), seat, events);
    entries.iter().map(Entry::text).collect()
}

fn named(state: &GameState, player: PlayerId) -> String {
    state.player(player).name.clone()
}

#[test]
fn a_stolen_card_shows_only_to_the_thief_and_the_victim() {
    let state = after_setup(7);
    let theft = [Event::CardStolen {
        thief: FIRST,
        victim: SECOND,
        resource: Resource::Wheat,
    }];
    let (thief, victim) = (named(&state, FIRST), named(&state, SECOND));
    for player in [FIRST, SECOND] {
        let known = format!("{thief} stole 1 wheat from {victim}");
        assert_eq!(texts(LocalSeat::Fixed(player), &theft), [known]);
    }
    for seat in [LocalSeat::Fixed(THIRD), LocalSeat::HotSeat] {
        let hidden = format!("{thief} stole a card from {victim}");
        assert_eq!(texts(seat, &theft), [hidden]);
    }
}

fn grant(player: PlayerId, resource: Resource, count: u32) -> Event {
    Event::ResourceGranted {
        player,
        resource,
        count,
        tile: TileId(0),
    }
}

#[test]
fn a_roll_and_the_cards_it_gives_stay_out_of_the_chat() {
    let roll = Event::DiceRolled {
        player: FIRST,
        dice: Dice {
            first: 2,
            second: 4,
        },
    };
    let events = [roll, grant(FIRST, Resource::Wheat, 1)];
    assert_eq!(texts(LocalSeat::HotSeat, &events), [""; 0]);
}

#[test]
fn a_player_gets_one_line_for_all_the_cards_of_a_settlement() {
    let events = [
        grant(FIRST, Resource::Wheat, 1),
        grant(SECOND, Resource::Wood, 1),
        grant(FIRST, Resource::Wheat, 2),
    ];
    let state = after_setup(7);
    let expected = [
        format!("{} got 3 wheat", named(&state, FIRST)),
        format!("{} got 1 wood", named(&state, SECOND)),
    ];
    assert_eq!(texts(LocalSeat::HotSeat, &events), expected);
}

#[test]
fn the_chat_keeps_the_newest_entries() {
    let mut chat = Chat::default();
    let entry = |number: usize| Entry::default().action(number.to_string());
    for number in 0..MOST_ENTRIES + 10 {
        chat.add(entry(number));
    }
    assert_eq!(chat.texts().len(), MOST_ENTRIES);
    assert_eq!(chat.entries().next(), Some(&entry(10)));
    assert_eq!(chat.entries().last(), Some(&entry(MOST_ENTRIES + 9)));
}
