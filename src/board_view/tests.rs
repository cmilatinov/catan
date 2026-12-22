use super::*;
use crate::rules::HexGrid;

#[test]
fn neighbouring_tiles_never_show_their_picture_the_same_way_round() {
    let grid = HexGrid::standard();
    let turn = |tile| tile_transform(tile, grid.tile_position(tile, TILE_RADIUS)).rotation;
    let shared = grid.edges().map(|edge| grid.edge_tiles(edge));
    for tiles in shared.filter(|tiles| tiles.len() == 2) {
        assert!(turn(tiles[0]).angle_to(&turn(tiles[1])) > 1.0, "{tiles:?}");
    }
}
