//! The tray the dice are thrown into: an invisible floor and walls of their own, so the
//! throw does not depend on the table model.

use std::f32::consts::FRAC_PI_2;

use nalgebra::UnitQuaternion;
use nalgebra_glm::Vec3;

use super::DIE_HALF_EXTENT;

/// How thick the floor and walls are.
const WALL_THICKNESS: f32 = 0.5;
/// How high the walls rise above the floor: above the highest throw.
const WALL_HEIGHT: f32 = 4.0;
/// How far off the floor a die's centre may sit and still rest on it.
const FLOOR_TOLERANCE: f32 = 0.05;

/// A static box the dice collide with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrayBox {
    pub centre: Vec3,
    pub half_extents: Vec3,
    pub rotation: UnitQuaternion<f32>,
}

/// A rectangle of floor walled on four sides, plus any obstacles inside it. The dice are
/// thrown along the tray, from its near end towards its far end.
#[derive(Debug, Clone, PartialEq)]
pub struct DiceTray {
    /// The centre of the floor's top face.
    pub floor_centre: Vec3,
    /// The turn about the vertical axis from world +X to the direction of the throw.
    pub heading: UnitQuaternion<f32>,
    /// Half the floor's length along the throw.
    pub half_length: f32,
    /// Half the floor's width across the throw.
    pub half_width: f32,
    /// Boxes inside the tray, such as a groove for a test die to lean in.
    pub obstacles: Vec<TrayBox>,
}

/// A point in the tray's own axes: along the throw, up from the floor, and across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrayPoint {
    pub along: f32,
    pub up: f32,
    pub across: f32,
}

impl DiceTray {
    /// The tray on the felt to the left of the board, running away from the table
    /// camera, where the camera shows it clear of the board, the scoreboard and the hand.
    pub fn beside_board() -> Self {
        Self {
            floor_centre: Vec3::new(-9.0, 0.0, 0.0),
            heading: UnitQuaternion::from_axis_angle(&Vec3::y_axis(), -FRAC_PI_2),
            half_length: 3.75,
            half_width: 1.0,
            obstacles: Vec::new(),
        }
    }

    /// The world position of `point`.
    pub fn world(&self, point: TrayPoint) -> Vec3 {
        self.floor_centre + self.heading * Vec3::new(point.along, point.up, point.across)
    }

    /// The world direction of a direction in the tray's own axes.
    pub fn world_direction(&self, direction: TrayPoint) -> Vec3 {
        self.heading * Vec3::new(direction.along, direction.up, direction.across)
    }

    /// `position` in the tray's own axes.
    pub fn local(&self, position: &Vec3) -> TrayPoint {
        let offset = self.heading.inverse() * (position - self.floor_centre);
        TrayPoint {
            along: offset.x,
            up: offset.y,
            across: offset.z,
        }
    }

    /// The floor, the four walls and the obstacles.
    pub fn boxes(&self) -> Vec<TrayBox> {
        let half = WALL_THICKNESS * 0.5;
        let rise = WALL_HEIGHT * 0.5;
        let along = self.half_length + half;
        let across = self.half_width + half;
        let mut boxes = vec![
            self.upright(
                TrayPoint {
                    along: 0.0,
                    up: -half,
                    across: 0.0,
                },
                Vec3::new(along + half, half, across + half),
            ),
            self.end_wall(along, rise, across + half),
            self.end_wall(-along, rise, across + half),
            self.side_wall(across, rise, along + half),
            self.side_wall(-across, rise, along + half),
        ];
        boxes.extend_from_slice(&self.obstacles);
        boxes
    }

    fn end_wall(&self, along: f32, rise: f32, half_width: f32) -> TrayBox {
        let point = TrayPoint {
            along,
            up: rise,
            across: 0.0,
        };
        self.upright(point, Vec3::new(WALL_THICKNESS * 0.5, rise, half_width))
    }

    fn side_wall(&self, across: f32, rise: f32, half_length: f32) -> TrayBox {
        let point = TrayPoint {
            along: 0.0,
            up: rise,
            across,
        };
        self.upright(point, Vec3::new(half_length, rise, WALL_THICKNESS * 0.5))
    }

    /// A box at `centre` in the tray's axes, with `half_extents` along, up and across.
    fn upright(&self, centre: TrayPoint, half_extents: Vec3) -> TrayBox {
        TrayBox {
            centre: self.world(centre),
            half_extents,
            rotation: self.heading,
        }
    }

    /// Whether a die centred at `position` lies on the floor between the walls, not on
    /// the other die or an obstacle.
    pub fn rests_on_floor(&self, position: &Vec3) -> bool {
        let point = self.local(position);
        point.along.abs() <= self.half_length
            && point.across.abs() <= self.half_width
            && (point.up - DIE_HALF_EXTENT).abs() <= FLOOR_TOLERANCE
    }
}
