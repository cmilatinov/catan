//! The flat meshes of the marks: polygons and the bands round them, facing up, each
//! [`MARK_DEPTH`] above its origin.

use std::f32::consts::TAU;

use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use nalgebra_glm::{vec3, Vec3};

use crate::board_view::{BoardView, ViewResult, TILE_RADIUS};
use crate::rules::PlanePoint;

use super::{Layers, MarkShape, MARK_DEPTH};

const CIRCLE_CORNERS: u32 = 48;
const HEXAGON_CORNERS: u32 = 6;
const CORNER_RADIUS: f32 = TILE_RADIUS * 0.19;
/// Wide enough to clear the settlement inside.
const UPGRADE_RADIUS: f32 = TILE_RADIUS * 0.35;
/// The part of a ring's radius its band takes.
const RING_BAND: f32 = 0.18;
/// On the picture of a tile, inside its light frame, where a white outline would not show.
const TILE_MARK_RADIUS: f32 = TILE_RADIUS * 0.85;
const TILE_BAND: f32 = 0.05;
const STRIP: Rectangle = Rectangle {
    half_length: TILE_RADIUS * 0.30,
    half_width: TILE_RADIUS * 0.06,
};
const STRIP_BAND: f32 = TILE_RADIUS * 0.02;

/// The meshes of each [`MarkShape`].
pub(super) struct Shapes {
    corner: Layers<AssetRef<Mesh>>,
    upgrade: Layers<AssetRef<Mesh>>,
    edge: Layers<AssetRef<Mesh>>,
    tile: Layers<AssetRef<Mesh>>,
}

impl Shapes {
    pub(super) fn new(view: &BoardView<'_>) -> ViewResult<Self> {
        Ok(Self {
            corner: load(view, MarkShape::Corner)?,
            upgrade: load(view, MarkShape::Upgrade)?,
            edge: load(view, MarkShape::Edge)?,
            tile: load(view, MarkShape::Tile)?,
        })
    }

    pub(super) fn of(&self, shape: MarkShape) -> &Layers<AssetRef<Mesh>> {
        match shape {
            MarkShape::Corner => &self.corner,
            MarkShape::Upgrade => &self.upgrade,
            MarkShape::Edge => &self.edge,
            MarkShape::Tile => &self.tile,
        }
    }
}

fn load(view: &BoardView<'_>, shape: MarkShape) -> ViewResult<Layers<AssetRef<Mesh>>> {
    let assets = view.registries.assets();
    let create = |layer: &str, mesh| -> ViewResult<AssetRef<Mesh>> {
        let name = format!("catan/highlights/{shape:?}_{layer}");
        Ok(Some(assets.create_or_update(name, mesh)?).into())
    };
    let meshes = meshes(shape);
    Ok(Layers {
        fill: create("fill", meshes.fill)?,
        edge: create("edge", meshes.edge)?,
    })
}

pub(super) fn meshes(shape: MarkShape) -> Layers<Mesh> {
    match shape {
        MarkShape::Corner => ring(CIRCLE_CORNERS, CORNER_RADIUS, RING_BAND),
        MarkShape::Upgrade => ring(CIRCLE_CORNERS, UPGRADE_RADIUS, RING_BAND),
        MarkShape::Tile => ring(HEXAGON_CORNERS, TILE_MARK_RADIUS, TILE_BAND),
        MarkShape::Edge => outlined(&STRIP.corners(), &STRIP.inset(STRIP_BAND).corners()),
    }
}

/// A rectangle around the origin, its length along X.
struct Rectangle {
    half_length: f32,
    half_width: f32,
}

impl Rectangle {
    fn inset(&self, by: f32) -> Self {
        Self {
            half_length: self.half_length - by,
            half_width: self.half_width - by,
        }
    }

    fn corners(&self) -> Vec<PlanePoint> {
        let (x, z) = (self.half_length, self.half_width);
        vec![
            PlanePoint::new(x, z),
            PlanePoint::new(x, -z),
            PlanePoint::new(-x, -z),
            PlanePoint::new(-x, z),
        ]
    }
}

fn ring(corners: u32, radius: f32, band: f32) -> Layers<Mesh> {
    outlined(
        &polygon(corners, radius),
        &polygon(corners, radius * (1.0 - band)),
    )
}

/// The corners of a regular polygon around the origin, the first on the Z axis as a tile's.
fn polygon(corners: u32, radius: f32) -> Vec<PlanePoint> {
    (0..corners)
        .map(|corner| {
            let (sin, cos) = (corner as f32 / corners as f32 * TAU).sin_cos();
            PlanePoint::new(radius * sin, radius * cos)
        })
        .collect()
}

/// The area inside `inner` as the fill and the band between it and `outer` as the edge.
/// Both run clockwise seen from above, with as many corners.
fn outlined(outer: &[PlanePoint], inner: &[PlanePoint]) -> Layers<Mesh> {
    let corners = inner.len() as u32;
    let around = |corner: u32| (corner + 1) % corners;
    let fan = (1..corners - 1).flat_map(|corner| [0, corner + 1, corner]);
    let band = (0..corners).flat_map(|corner| {
        let [next, inside, next_inside] =
            [around(corner), corner + corners, around(corner) + corners];
        [corner, inside, next_inside, corner, next_inside, next]
    });
    Layers {
        fill: flat_mesh(inner.iter(), fan.collect()),
        edge: flat_mesh(outer.iter().chain(inner), band.collect()),
    }
}

fn flat_mesh<'a>(corners: impl Iterator<Item = &'a PlanePoint>, indices: Vec<u32>) -> Mesh {
    let vertices: Vec<Vec3> = corners.map(|at| vec3(at.x, MARK_DEPTH, at.z)).collect();
    Mesh {
        normals: vec![vec3(0.0, 1.0, 0.0); vertices.len()],
        vertices,
        indices,
        ..Mesh::new()
    }
}
