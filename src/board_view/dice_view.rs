//! The two dice on the table: the Roll button throws them in the physics, the board plays
//! the throw's recording back, and the roll goes to the rules once they rest.

use calyx_engine::assets::material::{Material, MaterialTexture, ShaderVariableValue};
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::texture::Texture;
use calyx_engine::assets::{AssetHandle, AssetRef};
use calyx_engine::component::ComponentTransform;
use calyx_engine::math::Transform;
use calyx_engine::scene::{GameObject, Scene};
use nalgebra_glm::Vec3;

use crate::dice::{throw_dice, DiceThrow, DiceTray, DiePose, TrayPoint, DIE_HALF_EXTENT};
use crate::rules::{Dice, ThrowSeed};

use super::{BoardView, ViewResult};

/// Dice are polished: glossier than the board's card and wood.
const DIE_ROUGHNESS: f32 = 0.26;

/// The dice models, and the throw they play back while they tumble.
pub(super) struct DiceView {
    tray: DiceTray,
    first: GameObject,
    second: GameObject,
    tumble: Option<Tumble>,
}

/// A throw being played back, and how far into it the board is.
struct Tumble {
    throw: DiceThrow,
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

    /// Throws the dice from `seed`; the board plays the throw back from the next frame.
    pub(super) fn throw(&mut self, view: &BoardView<'_>, seed: ThrowSeed) {
        let throw = throw_dice(view.registries, &self.tray, seed);
        self.tumble = Some(Tumble {
            throw,
            elapsed: 0.0,
        });
    }

    /// Moves the dice `seconds` further through the throw, and returns the faces up on the
    /// frame they come to rest.
    pub(super) fn advance(&mut self, scene: &mut Scene, seconds: f32) -> Option<Dice> {
        let tumble = self.tumble.as_mut()?;
        tumble.elapsed += seconds;
        let recording = &tumble.throw.recording;
        if let Some(frame) = recording.frame_at(tumble.elapsed) {
            place(scene, self.first, &frame.first);
            place(scene, self.second, &frame.second);
        }
        if tumble.elapsed < recording.duration() {
            return None;
        }
        self.tumble.take().map(|tumble| tumble.throw.dice)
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
    let assets = view.registries.assets();
    let key = format!("catan/board_materials/{texture}");
    if let Ok(material) = assets.load::<Material>(&key) {
        return Ok(Some(material).into());
    }
    let shader = assets.load("shaders/mesh/pbr")?;
    let mut material = Material::from_shader(view.registries, shader);
    material.set_variable("base_color_factor", ShaderVariableValue::Color([1.0; 4]));
    material.set_variable("roughness", ShaderVariableValue::Float(DIE_ROUGHNESS));
    material.set_variable("metallic", ShaderVariableValue::Float(0.0));
    let texture: AssetHandle<Texture> = assets.load(texture)?;
    material.set_variable(
        "base_color_texture",
        ShaderVariableValue::Texture2D(MaterialTexture::Asset(Some(texture).into())),
    );
    Ok(Some(assets.create(key, material)?).into())
}
