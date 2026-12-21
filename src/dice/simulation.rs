//! Throwing the dice: the throw runs in its own headless scene in the engine's physics,
//! one fixed step at a time, until both dice rest.

use calyx_engine::component::{
    ColliderShape, ComponentCollider, ComponentID, ComponentRigidBody, ComponentTransform,
};
use calyx_engine::core::Time;
use calyx_engine::math::Transform;
use calyx_engine::physics::{PhysicsConfiguration, PhysicsContext};
use calyx_engine::registries::Registries;
use calyx_engine::scene::{GameObject, Scene};
use nalgebra::UnitQuaternion;
use nalgebra_glm::Vec3;

use crate::rules::{Dice, ThrowSeed};

use super::conditions::{DieStart, ThrowConditions, ThrowDraws};
use super::faces::up_face;
use super::recording::{DiceFrame, DiceRecording, DiePose};
use super::tray::{DiceTray, TrayBox};
use super::DIE_HALF_EXTENT;

/// How many throws are tried before the last one's nearest faces are taken as they lie.
pub const MAX_ATTEMPTS: u32 = 8;
/// The longest a throw runs before it counts as not resting: ten seconds.
const MAX_STEPS: u32 = 600;
/// How many steps the push lasts, from the first.
const PUSH_STEPS: u32 = 30;
/// How many steps in a row both dice must stay put to rest.
const REST_STEPS: u32 = 12;
/// The most a resting die moves in one step, in world units, and turns, in radians.
const REST_DISTANCE: f32 = 2.0e-4;
const REST_ANGLE: f32 = 1.0e-3;
/// Gravity in the tray. The table is about twenty times life size, so real gravity would
/// look slow; this keeps the tumble brisk without tunnelling.
const GRAVITY: f32 = -40.0;
const DIE_FRICTION: f32 = 0.9;
const TRAY_FRICTION: f32 = 1.0;

/// A throw that came to rest: the faces up, and the recording of the throw that landed.
#[derive(Debug, Clone, PartialEq)]
pub struct DiceThrow {
    pub dice: Dice,
    pub recording: DiceRecording,
    /// How many throws it took, the first included: more than one when a die leaned.
    pub attempts: u32,
}

/// Throws the dice into `tray` from conditions drawn from `seed`, rethrowing while a die
/// leans, and returns the faces up and the recording of the throw that landed.
pub fn throw_dice(registries: &Registries, tray: &DiceTray, seed: ThrowSeed) -> DiceThrow {
    let mut draws = ThrowDraws::new(seed);
    throw_with(registries, tray, || draws.next(tray))
}

/// [`throw_dice`] with the conditions of each throw, rethrows included, from `conditions`.
pub fn throw_with(
    registries: &Registries,
    tray: &DiceTray,
    mut conditions: impl FnMut() -> ThrowConditions,
) -> DiceThrow {
    let mut attempts = 0;
    loop {
        attempts += 1;
        let landed = settle(registries, tray, &conditions());
        match landed.flat_faces(tray) {
            Some(dice) => return landed.into_throw(dice, attempts),
            None if attempts >= MAX_ATTEMPTS => {
                let dice = landed.recording.final_faces().unwrap_or(Dice {
                    first: 1,
                    second: 1,
                });
                return landed.into_throw(dice, attempts);
            }
            None => {}
        }
    }
}

/// One throw run until the dice rest or time runs out.
struct Landing {
    recording: DiceRecording,
    rested: bool,
}

impl Landing {
    /// The faces up, if both dice rest flat on the tray's floor.
    fn flat_faces(&self, tray: &DiceTray) -> Option<Dice> {
        let last = self.recording.frames().last()?;
        let face = |pose: &DiePose| {
            let up = up_face(&pose.rotation);
            (up.flat && tray.rests_on_floor(&pose.position)).then_some(up.face)
        };
        if !self.rested {
            return None;
        }
        Some(Dice {
            first: face(&last.first)?,
            second: face(&last.second)?,
        })
    }

    fn into_throw(self, dice: Dice, attempts: u32) -> DiceThrow {
        DiceThrow {
            dice,
            recording: self.recording,
            attempts,
        }
    }
}

fn settle(registries: &Registries, tray: &DiceTray, conditions: &ThrowConditions) -> Landing {
    let mut world = ThrowWorld::new(registries, tray, conditions);
    let mut recording = DiceRecording::default();
    let mut still = 0;
    for step in 0..MAX_STEPS {
        let frame = world.step(step, conditions.push);
        still = match recording.frames().last() {
            Some(previous) if at_rest(previous, &frame) => still + 1,
            _ => 0,
        };
        recording.push(frame);
        if still >= REST_STEPS {
            return Landing {
                recording,
                rested: true,
            };
        }
    }
    Landing {
        recording,
        rested: false,
    }
}

fn at_rest(previous: &DiceFrame, next: &DiceFrame) -> bool {
    pose_still(&previous.first, &next.first) && pose_still(&previous.second, &next.second)
}

fn pose_still(previous: &DiePose, next: &DiePose) -> bool {
    (next.position - previous.position).norm() <= REST_DISTANCE
        && previous.rotation.angle_to(&next.rotation) <= REST_ANGLE
}

/// The headless scene one throw runs in: the tray's static boxes and the two dice.
struct ThrowWorld {
    scene: Scene,
    first: GameObject,
    second: GameObject,
    time: Time,
}

impl ThrowWorld {
    fn new(registries: &Registries, tray: &DiceTray, conditions: &ThrowConditions) -> Self {
        let mut scene = registries.scene();
        for (index, tray_box) in tray.boxes().iter().enumerate() {
            spawn_tray_box(&mut scene, index, tray_box);
        }
        let first = spawn_die(&mut scene, "First die", &conditions.first);
        let second = spawn_die(&mut scene, "Second die", &conditions.second);
        scene.prepare();
        let mut time = Time::new(DiceRecording::STEPS_PER_SECOND);
        time.delta_time = 1.0 / DiceRecording::STEPS_PER_SECOND;
        time.time_scale = 1.0;
        Self {
            scene,
            first,
            second,
            time,
        }
    }

    /// Runs physics step `step`, with the push while it lasts, and returns the poses after.
    fn step(&mut self, step: u32, push: Vec3) -> DiceFrame {
        let pushing = if step < PUSH_STEPS {
            push
        } else {
            Vec3::zeros()
        };
        let configuration = PhysicsConfiguration {
            gravity: Vec3::new(0.0, GRAVITY, 0.0) + pushing,
            ..Default::default()
        };
        PhysicsContext::update(&mut self.scene, &self.time, &configuration);
        DiceFrame {
            first: self.pose(self.first),
            second: self.pose(self.second),
        }
    }

    fn pose(&self, die: GameObject) -> DiePose {
        let transform = self.scene.world_transform(die);
        DiePose {
            position: transform.position,
            rotation: transform.rotation,
        }
    }
}

fn spawn_tray_box(scene: &mut Scene, index: usize, tray_box: &TrayBox) {
    let object = spawn(
        scene,
        format!("Tray box {}", index + 1),
        tray_box.centre,
        tray_box.rotation,
    );
    scene.add_component(
        object,
        ComponentCollider {
            shape: ColliderShape::Cuboid {
                half_extents: tray_box.half_extents,
            },
            friction: TRAY_FRICTION,
            ..Default::default()
        },
    );
}

fn spawn_die(scene: &mut Scene, name: &str, start: &DieStart) -> GameObject {
    let die = spawn(scene, name.into(), start.position, start.rotation);
    scene.add_component(
        die,
        ComponentRigidBody {
            mass: 0.0,
            ..Default::default()
        },
    );
    scene.add_component(
        die,
        ComponentCollider {
            shape: ColliderShape::Cuboid {
                half_extents: Vec3::repeat(DIE_HALF_EXTENT),
            },
            friction: DIE_FRICTION,
            density: 1.0,
            ..Default::default()
        },
    );
    die
}

fn spawn(
    scene: &mut Scene,
    name: String,
    position: Vec3,
    rotation: UnitQuaternion<f32>,
) -> GameObject {
    let object = scene.create(
        Some(ComponentID {
            name,
            ..Default::default()
        }),
        None,
    );
    scene.write_component::<ComponentTransform, _>(object, |component| {
        component.transform = Transform::from_components(position, rotation, Vec3::repeat(1.0));
    });
    object
}
