//! What the chat says about each action of the game. It tells a screen only what the player
//! there may know: a stolen card stays between the thief and the victim, and a bought
//! development card with its buyer. Rolls and the cards they give are left out: they come every
//! turn, and the table shows them.

use crate::board_view::local_seat::LocalSeat;
use crate::board_view::screens::resource_name;
use crate::rules::{
    Event, GameState, PlayerId, Resource, ResourceCounts, Terrain, TileId, TradeAnswer, TradeOffer,
};

use super::Entry;

/// The cards a player got from the bank for a settlement of the setup.
struct Gain {
    player: PlayerId,
    cards: ResourceCounts,
}

/// The entries for `events`, which led to `state`, on the screen at `seat`.
pub(in super::super) fn describe(
    state: &GameState,
    seat: LocalSeat,
    events: &[Event],
) -> Vec<Entry> {
    let rolled = events
        .iter()
        .any(|event| matches!(event, Event::DiceRolled { .. }));
    let mut entries = Vec::new();
    let mut gains = Vec::new();
    for event in events {
        if let &Event::ResourceGranted {
            player,
            resource,
            count,
            ..
        } = event
        {
            if !rolled {
                gain(&mut gains, player, resource, count);
            }
            continue;
        }
        entries.extend(gains.drain(..).map(|gain| gained(state, &gain)));
        entries.extend(entry(state, seat, event));
    }
    entries.extend(gains.iter().map(|gain| gained(state, gain)));
    entries
}

fn gain(gains: &mut Vec<Gain>, player: PlayerId, resource: Resource, count: u32) {
    let known = gains.iter().position(|gain| gain.player == player);
    let index = known.unwrap_or_else(|| {
        gains.push(Gain {
            player,
            cards: ResourceCounts::default(),
        });
        gains.len() - 1
    });
    gains[index].cards.add(resource, count);
}

fn gained(state: &GameState, gain: &Gain) -> Entry {
    did(
        state,
        gain.player,
        format!("got {}", cards_text(&gain.cards)),
    )
}

/// An entry that says `player` did `what`.
fn did(state: &GameState, player: PlayerId, what: impl AsRef<str>) -> Entry {
    let what = format!(" {}", what.as_ref());
    Entry::default().name(state, player).action(what)
}

/// What the chat says about `event`, or nothing for a roll.
fn entry(state: &GameState, seat: LocalSeat, event: &Event) -> Option<Entry> {
    let entry = match event {
        Event::DiceRolled { .. } => return None,
        &Event::DevelopmentCardBought { player } => did(state, player, "bought a development card"),
        &Event::KnightPlayed { player, .. } => did(state, player, "played a knight"),
        &Event::LargestArmyChanged { holder } => did(state, holder, "has the largest army"),
        &Event::RoadBuildingPlayed { player } => did(state, player, "played road building"),
        Event::YearOfPlentyPlayed { player, cards } => {
            let cards = cards_text(cards);
            did(
                state,
                *player,
                format!("played year of plenty and got {cards}"),
            )
        }
        &Event::MonopolyPlayed { player, resource } => {
            let resource = lower_name(resource);
            did(state, player, format!("played monopoly on {resource}"))
        }
        &Event::MonopolyCardsTaken {
            player,
            victim,
            resource,
            count,
        } => {
            let taken = format!("took {count} {} from ", lower_name(resource));
            did(state, player, taken).name(state, victim)
        }
        &Event::SettlementPlaced { player, .. } => did(state, player, "built a settlement"),
        &Event::RoadPlaced { player, .. } => did(state, player, "built a road"),
        &Event::CityPlaced { player, .. } => did(state, player, "built a city"),
        &Event::ResourceGranted {
            player,
            resource,
            count,
            ..
        } => did(
            state,
            player,
            format!("got {count} {}", lower_name(resource)),
        ),
        &Event::BankShortage { resource, .. } => {
            let resource = lower_name(resource);
            Entry::default().action(format!(
                "The bank is short of {resource}, so nobody gets any"
            ))
        }
        &Event::TurnStarted { player, .. } => {
            Entry::default().name(state, player).action("'s turn")
        }
        &Event::LongestRoadChanged { holder } => match holder {
            Some(holder) => did(state, holder, "has the longest road"),
            None => Entry::default().action("Nobody has the longest road now"),
        },
        &Event::GameWon { player, points } => did(
            state,
            player,
            format!("won the game with {points} victory points"),
        ),
        Event::CardsDiscarded { player, cards } => {
            did(state, *player, discarded_text(cards.total()))
        }
        &Event::RobberMoved { player, tile } => {
            let place = place_text(state, tile);
            did(state, player, format!("moved the robber to {place}"))
        }
        &Event::CardStolen {
            thief,
            victim,
            resource,
        } => {
            let owner = seat.owner();
            let card = if owner == Some(thief) || owner == Some(victim) {
                format!("1 {}", lower_name(resource))
            } else {
                "a card".to_owned()
            };
            did(state, thief, format!("stole {card} from ")).name(state, victim)
        }
        Event::NothingToSteal { .. } => {
            Entry::default().action("The robber found nobody to steal from")
        }
        &Event::BankTraded {
            player,
            gave,
            count,
            received,
        } => {
            let (gave, received) = (lower_name(gave), lower_name(received));
            let trade = format!("traded {count} {gave} for 1 {received} with the bank");
            did(state, player, trade)
        }
        Event::TradeOffered { offer } => {
            did(state, offer.proposer, format!("offers {}", swap(offer)))
        }
        &Event::TradeAnswered { player, answer } => {
            let answer = match answer {
                TradeAnswer::Accept => "accepts the trade",
                TradeAnswer::Decline => "declines the trade",
            };
            did(state, player, answer)
        }
        Event::TradeAccepted { offer, partner } => {
            let trade = format!("traded {} with ", swap(offer));
            did(state, offer.proposer, trade).name(state, *partner)
        }
        Event::TradeCancelled { offer } => did(state, offer.proposer, "withdrew the trade"),
    };
    Some(entry)
}

fn swap(offer: &TradeOffer) -> String {
    format!(
        "{} for {}",
        cards_text(&offer.give),
        cards_text(&offer.want)
    )
}

fn discarded_text(count: u32) -> String {
    match count {
        1 => "discarded 1 card".to_owned(),
        _ => format!("discarded {count} cards"),
    }
}

/// The cards by kind, such as "2 wheat, 1 wood".
fn cards_text(cards: &ResourceCounts) -> String {
    let held = Resource::ALL
        .into_iter()
        .filter(|&resource| cards.get(resource) > 0);
    let kinds = held.map(|resource| format!("{} {}", cards.get(resource), lower_name(resource)));
    kinds.collect::<Vec<_>>().join(", ")
}

fn lower_name(resource: Resource) -> String {
    resource_name(resource).to_lowercase()
}

/// The tile by its land and number, such as "wheat (6)".
fn place_text(state: &GameState, tile: TileId) -> String {
    let tile = state.board().tile(tile);
    let land = match tile.terrain {
        Terrain::Forest => "wood",
        Terrain::Wheat => "wheat",
        Terrain::Sheep => "sheep",
        Terrain::Brick => "brick",
        Terrain::Stone => "stone",
        Terrain::Desert => "the desert",
    };
    match tile.token {
        Some(number) => format!("{land} ({number})"),
        None => land.to_owned(),
    }
}
