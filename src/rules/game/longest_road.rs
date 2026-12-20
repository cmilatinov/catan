//! Longest Road: each player's longest road and who holds the award.
//!
//! A player's road length is the longest trail over their road edges, using each edge at
//! most once, that does not pass through a corner holding another player's building. The
//! trail may end at such a corner. Every road and settlement placement recomputes the
//! holder, since a settlement can break an opponent's road.

use super::super::hex::{CornerId, EdgeId};
use super::{Event, GameState, PlayerId};

/// The shortest road that earns Longest Road.
pub const LONGEST_ROAD_MIN_LENGTH: usize = 5;
/// The victory points Longest Road is worth.
pub const LONGEST_ROAD_POINTS: u32 = 2;

impl GameState {
    /// The player holding Longest Road, if anyone does.
    pub fn longest_road_holder(&self) -> Option<PlayerId> {
        self.longest_road_holder
    }

    /// The length of `player`'s longest road.
    pub fn road_length(&self, player: PlayerId) -> usize {
        self.longest_trail(player).len()
    }

    /// The edges of one of `player`'s longest roads, in order along it.
    pub fn longest_trail(&self, player: PlayerId) -> Vec<EdgeId> {
        let mut longest = Vec::new();
        let mut trail = Vec::new();
        for corner in self.grid.corners() {
            self.extend_trail(player, corner, &mut trail, &mut longest);
        }
        longest
    }

    /// The victory points Longest Road gives `player`.
    pub(super) fn longest_road_points(&self, player: PlayerId) -> u32 {
        if self.longest_road_holder == Some(player) {
            LONGEST_ROAD_POINTS
        } else {
            0
        }
    }

    /// Moves Longest Road to whoever holds it after a placement. Returns an event when the
    /// holder changed.
    pub(super) fn update_longest_road(&mut self) -> Option<Event> {
        let holder = self.longest_road_leader();
        if holder == self.longest_road_holder {
            return None;
        }
        self.longest_road_holder = holder;
        Some(Event::LongestRoadChanged { holder })
    }

    /// Who holds Longest Road given the current roads. Nobody does below the minimum
    /// length. The holder keeps it while no road is longer; otherwise it goes to the single
    /// longest road, and back to nobody when the longest roads tie.
    fn longest_road_leader(&self) -> Option<PlayerId> {
        let lengths: Vec<(PlayerId, usize)> = (0..self.players.len())
            .map(PlayerId::from_index)
            .map(|player| (player, self.road_length(player)))
            .collect();
        let longest = lengths.iter().map(|&(_, length)| length).max()?;
        if longest < LONGEST_ROAD_MIN_LENGTH {
            return None;
        }
        let leaders: Vec<PlayerId> = lengths
            .iter()
            .filter(|&&(_, length)| length == longest)
            .map(|&(player, _)| player)
            .collect();
        match (self.longest_road_holder, leaders.as_slice()) {
            (Some(holder), _) if leaders.contains(&holder) => Some(holder),
            (_, &[leader]) => Some(leader),
            _ => None,
        }
    }

    /// Extends `trail`, which ends at `corner`, along each of `player`'s unused roads there,
    /// keeping the longest trail seen in `longest`.
    fn extend_trail(
        &self,
        player: PlayerId,
        corner: CornerId,
        trail: &mut Vec<EdgeId>,
        longest: &mut Vec<EdgeId>,
    ) {
        if trail.len() > longest.len() {
            longest.clone_from(trail);
        }
        if !trail.is_empty() && self.blocks_road(player, corner) {
            return;
        }
        for &edge in self.grid.corner_edges(corner) {
            if self.road(edge) != Some(player) || trail.contains(&edge) {
                continue;
            }
            trail.push(edge);
            self.extend_trail(player, self.other_end(edge, corner), trail, longest);
            trail.pop();
        }
    }

    /// Whether another player's building on `corner` stops `player`'s road there.
    fn blocks_road(&self, player: PlayerId, corner: CornerId) -> bool {
        self.building(corner)
            .is_some_and(|building| building.owner != player)
    }

    /// The end of `edge` that is not `corner`.
    fn other_end(&self, edge: EdgeId, corner: CornerId) -> CornerId {
        let [a, b] = self.grid.edge_corners(edge);
        if a == corner {
            b
        } else {
            a
        }
    }
}

#[cfg(test)]
mod tests;
