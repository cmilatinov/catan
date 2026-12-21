//! The tray the dice are thrown into: an invisible floor and walls of their own, so the
//! throw does not depend on the table model.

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

impl TrayBox {
    fn upright(centre: Vec3, half_extents: Vec3) -> Self {
        Self {
            centre,
            half_extents,
            rotation: UnitQuaternion::identity(),
        }
    }
}

/// A rectangle of floor walled on four sides, plus any obstacles inside it. The dice are
/// thrown from its -X end towards its +X end.
#[derive(Debug, Clone, PartialEq)]
pub struct DiceTray {
    /// The centre of the floor's top face.
    pub floor_centre: Vec3,
    /// Half the floor's length along X.
    pub half_length: f32,
    /// Half the floor's width along Z.
    pub half_width: f32,
    /// Boxes inside the tray, such as a groove for a test die to lean in.
    pub obstacles: Vec<TrayBox>,
}

impl DiceTray {
    /// The tray on the table beyond the board's far edge, where the table camera shows it
    /// clear of the board, the scoreboard and the turn panel.
    pub fn beside_board() -> Self {
        Self {
            floor_centre: Vec3::new(2.0, 0.0, 7.5),
            half_length: 3.5,
            half_width: 0.9,
            obstacles: Vec::new(),
        }
    }

    /// The floor, the four walls and the obstacles.
    pub fn boxes(&self) -> Vec<TrayBox> {
        let half = WALL_THICKNESS * 0.5;
        let rise = WALL_HEIGHT * 0.5;
        let centre = self.floor_centre;
        let along = self.half_length + half;
        let across = self.half_width + half;
        let mut boxes = vec![
            TrayBox::upright(
                centre - Vec3::new(0.0, half, 0.0),
                Vec3::new(along + half, half, across + half),
            ),
            TrayBox::upright(
                centre + Vec3::new(along, rise, 0.0),
                Vec3::new(half, rise, across + half),
            ),
            TrayBox::upright(
                centre + Vec3::new(-along, rise, 0.0),
                Vec3::new(half, rise, across + half),
            ),
            TrayBox::upright(
                centre + Vec3::new(0.0, rise, across),
                Vec3::new(along + half, rise, half),
            ),
            TrayBox::upright(
                centre + Vec3::new(0.0, rise, -across),
                Vec3::new(along + half, rise, half),
            ),
        ];
        boxes.extend_from_slice(&self.obstacles);
        boxes
    }

    /// Whether a die centred at `position` lies on the floor between the walls, not on
    /// the other die or an obstacle.
    pub fn rests_on_floor(&self, position: &Vec3) -> bool {
        let offset = position - self.floor_centre;
        offset.x.abs() <= self.half_length
            && offset.z.abs() <= self.half_width
            && (offset.y - DIE_HALF_EXTENT).abs() <= FLOOR_TOLERANCE
    }
}
