use std::f32::consts::FRAC_PI_2;
use std::f32::consts::FRAC_PI_4;

use calyx_engine::registries::Registries;
use calyx_engine::test_support::test_registries;
use nalgebra::UnitQuaternion;
use nalgebra_glm::Vec3;

use super::faces::local_normal;
use super::*;
use crate::online::Recording;
use crate::rules::{Dice, ThrowSeed, HIGHEST_FACE, LOWEST_FACE};

fn registries() -> Registries {
    test_registries()
}

/// A rotation that turns `face` straight up.
fn face_up(face: u32) -> UnitQuaternion<f32> {
    UnitQuaternion::rotation_between(&local_normal(face), &Vec3::y())
        .unwrap_or_else(|| UnitQuaternion::from_axis_angle(&Vec3::x_axis(), std::f32::consts::PI))
}

/// A die dropped, still, from just above the tray floor `along` the tray from its centre.
fn dropped(tray: &DiceTray, along: f32, rotation: UnitQuaternion<f32>) -> DieStart {
    DieStart {
        position: tray.world(TrayPoint {
            along,
            up: 0.4,
            across: 0.0,
        }),
        rotation,
        velocity: Vec3::zeros(),
        spin: Vec3::zeros(),
    }
}

fn gentle_drop(tray: &DiceTray, first: u32, second: u32) -> ThrowConditions {
    ThrowConditions {
        first: dropped(tray, 0.5, face_up(first)),
        second: dropped(tray, 2.0, face_up(second)),
    }
}

#[test]
fn the_face_up_is_read_from_the_rotation() {
    for face in LOWEST_FACE..=HIGHEST_FACE {
        let up = up_face(&face_up(face));
        assert_eq!(up, UpFace { face, flat: true });
        assert_eq!(
            local_normal(face),
            -local_normal(7 - face),
            "opposite of {face}"
        );
    }
}

#[test]
fn a_leaning_die_is_not_flat() {
    let leaning = UnitQuaternion::from_axis_angle(&Vec3::z_axis(), FRAC_PI_4);
    assert!(!up_face(&leaning).flat);
    let slight = UnitQuaternion::from_axis_angle(&Vec3::z_axis(), 0.05);
    assert_eq!(
        up_face(&slight),
        UpFace {
            face: 1,
            flat: true
        }
    );
}

#[test]
fn dice_dropped_flat_rest_on_the_face_they_fell_on() {
    let tray = DiceTray::beside_board();
    let mut throws = 0;
    let throw = throw_with(&registries(), &tray, || {
        throws += 1;
        gentle_drop(&tray, 3, 5)
    });
    assert_eq!(
        throw.dice,
        Dice {
            first: 3,
            second: 5
        }
    );
    assert_eq!(throw.attempts, 1);
    assert_eq!(throws, 1);
}

#[test]
fn a_die_resting_in_a_groove_is_thrown_again() {
    let mut tray = DiceTray::beside_board();
    let groove = tray.world(TrayPoint {
        along: -2.0,
        up: 0.4,
        across: 0.0,
    });
    tray.obstacles = groove_at(&tray, groove);
    let leaning = tray.heading * UnitQuaternion::from_axis_angle(&Vec3::z_axis(), FRAC_PI_4);
    let into_groove = ThrowConditions {
        first: DieStart {
            position: groove + Vec3::new(0.0, 0.6, 0.0),
            rotation: leaning,
            velocity: Vec3::zeros(),
            spin: Vec3::zeros(),
        },
        ..gentle_drop(&tray, 4, 2)
    };
    let mut draws = [into_groove, gentle_drop(&tray, 6, 2)].into_iter();
    let throw = throw_with(&registries(), &tray, || draws.next().unwrap());
    assert_eq!(throw.attempts, 2);
    assert_eq!(
        throw.dice,
        Dice {
            first: 6,
            second: 2
        }
    );
    assert_eq!(throw.recording.final_faces(), Some(throw.dice));
}

/// Two plates at 45 degrees meeting across `tray` at `bottom`: a die that falls in leans.
fn groove_at(tray: &DiceTray, bottom: Vec3) -> Vec<TrayBox> {
    let half_extents = Vec3::new(1.0, 0.1, 1.0);
    [FRAC_PI_4, -FRAC_PI_4]
        .into_iter()
        .map(|angle| {
            let rotation = tray.heading * UnitQuaternion::from_axis_angle(&Vec3::z_axis(), angle);
            let up_slope = rotation * Vec3::x() * angle.signum();
            let normal = rotation * Vec3::y();
            TrayBox {
                centre: bottom + up_slope * half_extents.x - normal * half_extents.y,
                half_extents,
                rotation,
            }
        })
        .collect()
}

#[test]
fn a_seeded_throw_lands_flat_in_the_tray_and_repeats() {
    let registries = registries();
    let tray = DiceTray::beside_board();
    let seed = ThrowSeed { value: 7 };
    let throw = throw_dice(&registries, &tray, seed);
    assert!(throw.dice.is_valid(), "{:?}", throw.dice);
    let last = throw.recording.frames().last().copied().unwrap();
    for pose in [last.first, last.second] {
        assert!(up_face(&pose.rotation).flat);
        assert!(tray.rests_on_floor(&pose.position), "{:?}", pose.position);
    }
    assert!(throw.recording.frames().len() > 20, "the dice tumble first");
    assert_eq!(throw_dice(&registries, &tray, seed), throw);
}

#[test]
fn seeded_throws_show_every_face() {
    let registries = registries();
    let tray = DiceTray::beside_board();
    let mut seen = Vec::new();
    for value in 0..24 {
        let throw = throw_dice(&registries, &tray, ThrowSeed { value });
        seen.extend([throw.dice.first, throw.dice.second]);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, (LOWEST_FACE..=HIGHEST_FACE).collect::<Vec<_>>());
}

#[test]
fn a_recording_replays_to_the_same_faces() {
    let tray = DiceTray::beside_board();
    let throw = throw_dice(&registries(), &tray, ThrowSeed { value: 11 });
    let relayed = Recording::from(&throw.recording);
    let replayed = DiceRecording::try_from(&relayed).unwrap();
    assert_eq!(replayed, throw.recording);
    assert_eq!(replayed.final_faces(), Some(throw.dice));
    let end = replayed.frame_at(replayed.duration() + 1.0);
    assert_eq!(end, replayed.frames().last().copied());
}

#[test]
fn between_two_physics_steps_the_dice_are_part_of_the_way() {
    let tray = DiceTray::beside_board();
    let recording = throw_dice(&registries(), &tray, ThrowSeed { value: 11 }).recording;
    let step = 1.0 / DiceRecording::STEPS_PER_SECOND;
    let (from, to) = (recording.frames()[10].first, recording.frames()[11].first);
    let halfway = recording.frame_at(10.5 * step).unwrap().first;
    let middle = (from.position + to.position) * 0.5;
    assert!((halfway.position - middle).norm() < 1.0e-3);
    let turn = from.rotation.angle_to(&to.rotation);
    assert!((from.rotation.angle_to(&halfway.rotation) - turn * 0.5).abs() < 1.0e-3);
    assert!((halfway.rotation.angle_to(&to.rotation) - turn * 0.5).abs() < 1.0e-3);
}

#[test]
fn bytes_that_are_not_a_recording_are_refused() {
    let recording = DiceRecording::from_bytes(&DiceRecording::default().to_bytes());
    assert_eq!(recording, Ok(DiceRecording::default()));
    assert_eq!(
        DiceRecording::from_bytes(b"nope"),
        Err(RecordingError::NotARecording)
    );
    let throw = throw_with(&registries(), &DiceTray::beside_board(), || {
        gentle_drop(&DiceTray::beside_board(), 1, 1)
    });
    let mut bytes = throw.recording.to_bytes();
    bytes.pop();
    assert!(matches!(
        DiceRecording::from_bytes(&bytes),
        Err(RecordingError::Truncated { .. })
    ));
}

#[test]
fn a_quarter_turn_shows_a_side_face() {
    let turned = UnitQuaternion::from_axis_angle(&Vec3::x_axis(), -FRAC_PI_2);
    assert_eq!(up_face(&turned).face, 3);
}

#[test]
fn the_dice_leave_the_hand_moving_down_the_tray_and_spinning() {
    let tray = DiceTray::beside_board();
    let conditions = ThrowDraws::new(ThrowSeed { value: 7 }).next(&tray);
    let throw = throw_with(&registries(), &tray, || conditions);
    let first_step = throw.recording.frames()[0];
    for (start, pose) in [
        (conditions.first, first_step.first),
        (conditions.second, first_step.second),
    ] {
        let travelled = tray.local(&pose.position).along - tray.local(&start.position).along;
        assert!(travelled > 0.1, "moved {travelled} along the tray");
        assert!(start.rotation.angle_to(&pose.rotation) > 0.05, "spins");
    }
}

#[test]
fn every_seeded_throw_repeats_exactly() {
    let registries = registries();
    let tray = DiceTray::beside_board();
    let differing: Vec<u64> = (0..40)
        .filter(|&value| {
            let seed = ThrowSeed { value };
            throw_dice(&registries, &tray, seed) != throw_dice(&registries, &tray, seed)
        })
        .collect();
    assert_eq!(differing, Vec::<u64>::new(), "seeds whose throws differ");
}
