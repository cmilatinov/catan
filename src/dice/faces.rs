//! Which face of a die points up.

use nalgebra::UnitQuaternion;
use nalgebra_glm::Vec3;

use crate::rules::{HIGHEST_FACE, LOWEST_FACE};

/// The least cosine between a face's normal and straight up for the die to count as lying
/// flat on that face: about 10 degrees of tilt.
const FLAT_COSINE: f32 = 0.985;

/// The face of a die pointing most nearly up, and whether the die lies flat on the
/// opposite face rather than leaning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpFace {
    pub face: u32,
    pub flat: bool,
}

/// The face of a die with `rotation` whose normal points most nearly up.
pub fn up_face(rotation: &UnitQuaternion<f32>) -> UpFace {
    let best = (LOWEST_FACE..=HIGHEST_FACE)
        .map(|face| FaceHeight {
            face,
            cosine: (rotation * local_normal(face)).dot(&Vec3::y()),
        })
        .max_by(|a, b| a.cosine.total_cmp(&b.cosine))
        .expect("a die has faces");
    UpFace {
        face: best.face,
        flat: best.cosine >= FLAT_COSINE,
    }
}

/// How nearly a face points up: the cosine between its normal and straight up.
struct FaceHeight {
    face: u32,
    cosine: f32,
}

/// The outward normal of `face` in the die's own frame. Opposite faces add up to 7, as on
/// a real die, and the model's pips follow this layout.
pub(crate) fn local_normal(face: u32) -> Vec3 {
    match face {
        1 => Vec3::y(),
        6 => -Vec3::y(),
        2 => Vec3::x(),
        5 => -Vec3::x(),
        3 => Vec3::z(),
        4 => -Vec3::z(),
        _ => panic!("a die has no face {face}"),
    }
}
