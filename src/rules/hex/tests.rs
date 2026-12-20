use std::collections::HashSet;

use super::*;

const RADIUS: f32 = 1.0;

fn close(a: PlanePoint, b: PlanePoint) -> bool {
    a.distance_squared(b) < 1e-8
}

#[test]
fn standard_board_has_19_tiles_54_corners_and_72_edges() {
    let grid = HexGrid::standard();
    assert_eq!(grid.tile_count(), 19);
    assert_eq!(grid.corner_count(), 54);
    assert_eq!(grid.edge_count(), 72);
    assert_eq!(grid.coastal_edges().len(), 30);
}

#[test]
fn ids_are_the_same_for_every_build() {
    let a = HexGrid::standard();
    let b = HexGrid::standard();
    for tile in a.tiles() {
        assert_eq!(a.coord(tile), b.coord(tile));
        assert_eq!(a.tile_corners(tile), b.tile_corners(tile));
        assert_eq!(a.tile_edges(tile), b.tile_edges(tile));
    }
}

#[test]
fn every_corner_and_edge_sits_at_its_own_position() {
    let grid = HexGrid::standard();
    let corners: Vec<_> = grid
        .corners()
        .map(|c| grid.corner_position(c, RADIUS))
        .collect();
    let edges: Vec<_> = grid
        .edges()
        .map(|e| grid.edge_position(e, RADIUS))
        .collect();
    for (i, a) in corners.iter().enumerate() {
        for b in &corners[i + 1..] {
            assert!(!close(*a, *b), "two corner ids share a position");
        }
    }
    for (i, a) in edges.iter().enumerate() {
        for b in &edges[i + 1..] {
            assert!(!close(*a, *b), "two edge ids share a position");
        }
    }
}

#[test]
fn neighbouring_tiles_share_the_ids_of_their_common_corners_and_edge() {
    let grid = HexGrid::standard();
    for tile in grid.tiles() {
        for &neighbor in grid.tile_neighbors(tile) {
            let a: HashSet<_> = grid.tile_corners(tile).into_iter().collect();
            let b: HashSet<_> = grid.tile_corners(neighbor).into_iter().collect();
            assert_eq!(a.intersection(&b).count(), 2);
            let a: HashSet<_> = grid.tile_edges(tile).into_iter().collect();
            let b: HashSet<_> = grid.tile_edges(neighbor).into_iter().collect();
            assert_eq!(a.intersection(&b).count(), 1);
        }
    }
}

#[test]
fn tile_corners_match_the_hex_tile_model() {
    let grid = HexGrid::standard();
    let centre = grid.tile_at(Axial::new(0, 0)).unwrap();
    assert!(close(
        grid.tile_position(centre, RADIUS),
        PlanePoint::new(0.0, 0.0)
    ));
    let expected = [
        (0.0, 1.0),
        (0.866_025_4, 0.5),
        (0.866_025_4, -0.5),
        (0.0, -1.0),
        (-0.866_025_4, -0.5),
        (-0.866_025_4, 0.5),
    ];
    for (corner, (x, z)) in grid.tile_corners(centre).into_iter().zip(expected) {
        assert!(close(
            grid.corner_position(corner, RADIUS),
            PlanePoint::new(x, z)
        ));
    }
}

#[test]
fn corner_positions_scale_with_the_tile_radius() {
    let grid = HexGrid::standard();
    for corner in grid.corners() {
        let unit = grid.corner_position(corner, 1.0);
        let scaled = grid.corner_position(corner, 2.5);
        assert!(close(scaled, PlanePoint::new(unit.x * 2.5, unit.z * 2.5)));
    }
}

#[test]
fn corner_tiles_are_the_tiles_listing_that_corner() {
    let grid = HexGrid::standard();
    for corner in grid.corners() {
        let tiles = grid.corner_tiles(corner);
        assert!((1..=3).contains(&tiles.len()));
        let expected: Vec<_> = grid
            .tiles()
            .filter(|&t| grid.tile_corners(t).contains(&corner))
            .collect();
        assert_eq!(tiles, expected.as_slice());
    }
    // 24 inner corners touch three tiles; the 30 coastal ones touch one or two.
    let three = grid
        .corners()
        .filter(|&c| grid.corner_tiles(c).len() == 3)
        .count();
    assert_eq!(three, 24);
}

#[test]
fn corner_edges_are_the_edges_ending_at_that_corner() {
    let grid = HexGrid::standard();
    for corner in grid.corners() {
        let edges = grid.corner_edges(corner);
        assert!((2..=3).contains(&edges.len()));
        for &edge in edges {
            assert!(grid.edge_corners(edge).contains(&corner));
        }
        let expected = grid
            .edges()
            .filter(|&e| grid.edge_corners(e).contains(&corner))
            .count();
        assert_eq!(edges.len(), expected);
    }
}

#[test]
fn edge_corners_are_neighbouring_corners_of_its_tiles() {
    let grid = HexGrid::standard();
    for edge in grid.edges() {
        let [a, b] = grid.edge_corners(edge);
        assert_ne!(a, b);
        let length = grid
            .corner_position(a, RADIUS)
            .distance_squared(grid.corner_position(b, RADIUS))
            .sqrt();
        assert!((length - RADIUS).abs() < 1e-5);
        let tiles = grid.edge_tiles(edge);
        assert!((1..=2).contains(&tiles.len()));
        for &tile in tiles {
            assert!(grid.tile_corners(tile).contains(&a));
            assert!(grid.tile_corners(tile).contains(&b));
            assert!(grid.tile_edges(tile).contains(&edge));
        }
    }
}

#[test]
fn tile_neighbors_are_one_step_away() {
    let grid = HexGrid::standard();
    let centre = grid.tile_at(Axial::new(0, 0)).unwrap();
    assert_eq!(grid.tile_neighbors(centre).len(), 6);
    for tile in grid.tiles() {
        for &neighbor in grid.tile_neighbors(tile) {
            assert_eq!(grid.coord(tile).distance(grid.coord(neighbor)), 1);
        }
    }
}

#[test]
fn positions_round_trip_to_the_same_ids() {
    let grid = HexGrid::standard();
    for radius in [1.0, 0.5, 3.0] {
        for tile in grid.tiles() {
            let point = grid.tile_position(tile, radius);
            assert_eq!(grid.nearest_tile(point, radius), tile);
        }
        for corner in grid.corners() {
            let point = grid.corner_position(corner, radius);
            assert_eq!(grid.nearest_corner(point, radius), corner);
        }
        for edge in grid.edges() {
            let point = grid.edge_position(edge, radius);
            assert_eq!(grid.nearest_edge(point, radius), edge);
        }
    }
}

#[test]
fn points_near_an_id_resolve_to_it() {
    let grid = HexGrid::standard();
    let nudge = |p: PlanePoint| PlanePoint::new(p.x + 0.1, p.z - 0.15);
    for tile in grid.tiles() {
        // A point inside the tile, off its centre.
        let centre = grid.tile_position(tile, RADIUS);
        let inside = PlanePoint::new(centre.x + 0.4, centre.z + 0.3);
        assert_eq!(grid.nearest_tile(inside, RADIUS), tile);
    }
    for corner in grid.corners() {
        let point = nudge(grid.corner_position(corner, RADIUS));
        assert_eq!(grid.nearest_corner(point, RADIUS), corner);
    }
    for edge in grid.edges() {
        let point = nudge(grid.edge_position(edge, RADIUS));
        assert_eq!(grid.nearest_edge(point, RADIUS), edge);
    }
}

#[test]
fn tile_at_finds_board_coordinates_only() {
    let grid = HexGrid::standard();
    for tile in grid.tiles() {
        assert_eq!(grid.tile_at(grid.coord(tile)), Some(tile));
    }
    assert_eq!(grid.tile_at(Axial::new(3, 0)), None);
    assert_eq!(grid.tile_at(Axial::new(2, 1)), None);
}
