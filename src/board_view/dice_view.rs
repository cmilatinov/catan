//! The two dice on the table: the Roll button throws them in the physics, and the board
//! plays a throw's recording back before the roll applies, on the machine that rolled and on
//! every other machine of an online game alike.

use calyx_engine::assets::material::Material;
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::AssetRef;
use calyx_engine::component::ComponentTransform;
use calyx_engine::math::Transform;
use calyx_engine::scene::{GameObject, Scene};
use nalgebra_glm::Vec3;

use crate::dice::{
    throw_dice, DiceRecording, DiceThrow, DiceTray, DiePose, TrayPoint, DIE_HALF_EXTENT,
};
use crate::online::Recording;
use crate::rules::ThrowSeed;

use super::{BoardView, Finish, Maps, ViewResult};

/// The dice models, and the recording they play back while they tumble.
pub(super) struct DiceView {
    tray: DiceTray,
    first: GameObject,
    second: GameObject,
    tumble: Option<Tumble>,
}

/// A recorded throw being played back, and how far into it the board is.
struct Tumble {
    recording: DiceRecording,
    elapsed: f32,
}

impl DiceView {
    /// Places both dice at rest in the tray, showing 1 and 2.
    pub(super) fn new(view: &mut BoardView<'_>) -> ViewResult<Self> {
        let tray = DiceTray::beside_board();
        let mesh: AssetRef<Mesh> = Some(view.registries.assets().load("models/die")?).into();
        let resting = |along: f32| DiePose {
            position: tray.world(TrayPoint {
                along,
                up: DIE_HALF_EXTENT,
                across: 0.0,
            }),
            rotation: tray.heading,
        };
        let first = view.place(
            mesh.clone(),
            "First die".into(),
            die_transform(&resting(-0.4)),
            die_material(view, "die_ivory")?,
        );
        let second = view.place(
            mesh,
            "Second die".into(),
            die_transform(&resting(0.4)),
            die_material(view, "die_red")?,
        );
        Ok(Self {
            tray,
            first,
            second,
            tumble: None,
        })
    }

    /// Whether the dice are still tumbling, so the board takes no input.
    pub(super) fn tumbling(&self) -> bool {
        self.tumble.is_some()
    }

    /// Throws the dice from `seed` in the physics, without showing anything yet.
    pub(super) fn throw(&self, view: &BoardView<'_>, seed: ThrowSeed) -> DiceThrow {
        throw_dice(view.registries, &self.tray, seed)
    }

    /// Plays `recording` back from the next frame. Returns whether it could be read.
    pub(super) fn play(&mut self, recording: &Recording) -> bool {
        match DiceRecording::try_from(recording) {
            Ok(recording) => {
                self.tumble = Some(Tumble {
                    recording,
                    elapsed: 0.0,
                });
                true
            }
            Err(error) => {
                eprintln!("Catan skipped a dice tumble: {error}");
                false
            }
        }
    }

    /// Moves the dice `seconds` further through the throw they play back, if any.
    pub(super) fn advance(&mut self, scene: &mut Scene, seconds: f32) {
        let Some(tumble) = self.tumble.as_mut() else {
            return;
        };
        tumble.elapsed += seconds;
        if let Some(frame) = tumble.recording.frame_at(tumble.elapsed) {
            place(scene, self.first, &frame.first);
            place(scene, self.second, &frame.second);
        }
        if tumble.elapsed >= tumble.recording.duration() {
            self.tumble = None;
        }
    }
}

fn place(scene: &mut Scene, die: GameObject, pose: &DiePose) {
    scene.write_component::<ComponentTransform, _>(die, |component| {
        component.transform = die_transform(pose);
    });
}

fn die_transform(pose: &DiePose) -> Transform {
    Transform::from_components(pose.position, pose.rotation, Vec3::repeat(DIE_HALF_EXTENT))
}

fn die_material(view: &BoardView<'_>, texture: &str) -> ViewResult<AssetRef<Material>> {
    let base_colour = format!("textures/{texture}");
    let maps = Maps {
        base_colour: Some(&base_colour),
        normal: Some("textures/die_normal"),
        roughness: Some("textures/die_roughness"),
    };
    view.material(texture, maps, [1.0; 4], Finish::Mapped)
}
