//! See-through marks on the board where the player at the screen may choose something: a
//! ring on a corner, a strip along an edge, a wash over a tile. The mark under the pointer
//! brightens, takes a white edge and shows a ghost of the piece that would go there.
//!
//! Objects on one material fade together, so the resting marks share theirs, and the mark
//! under the pointer and the one it just left are drawn by an [`Overlay`] each.

use calyx_engine::assets::material::{Material, MaterialBlendMode, ShaderVariableValue};
use calyx_engine::assets::mesh::Mesh;
use calyx_engine::assets::{AssetHandle, AssetRef};
use calyx_engine::component::{ComponentID, ComponentTransform};
use calyx_engine::math::Transform;
use calyx_engine::scene::{GameObject, Scene};
use calyx_engine::ui::UiColor;
use nalgebra_glm::{vec3, Vec3};

use crate::rules::TileId;

use super::pieces::Spot;
use super::{BoardView, ViewResult};

mod shapes;
use shapes::Shapes;

/// How long a mark takes to brighten under the pointer and to dim once it left, in seconds.
const FADE_SECONDS: f32 = 0.1;
const BASE_COLOR: &str = "base_color_factor";

/// The heights of the see-through layers over the board, in board units. They are apart so
/// they do not flicker, and in this order because the engine blends the lowest first.
const IDLE_FILL_HEIGHT: f32 = 0.010;
const IDLE_EDGE_HEIGHT: f32 = 0.012;
const POINTED_FILL_HEIGHT: f32 = 0.014;
const POINTED_EDGE_HEIGHT: f32 = 0.016;
const GHOST_HEIGHT: f32 = 0.018;
/// How far below its flat shape the origin of a mark is. The engine blends see-through
/// objects farthest origin first, and a piece may stand anywhere on its tile. With the
/// origins of the marks this deep, every mark is farther than every ghost at any angle the
/// camera allows, so no mark paints over a ghost.
const MARK_DEPTH: f32 = 100.0;

/// Something on the board the player at the screen may pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Spot(Spot),
    Tile(TileId),
}

/// Where one choice is marked and where its piece would stand.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    pub(super) choice: Choice,
    pub(super) place: Transform,
    pub(super) piece: Transform,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MarkShape {
    /// A ring on a free corner.
    Corner,
    /// A ring round a settlement that can become a city.
    Upgrade,
    /// A strip along an edge.
    Edge,
    /// A wash over a tile, with an outline.
    Tile,
}

/// Every choice the player at the screen has, and the piece they place.
pub(super) struct Choices {
    pub(super) shape: MarkShape,
    pub(super) color: UiColor,
    pub(super) mesh: AssetRef<Mesh>,
    pub(super) material: AssetRef<Material>,
    pub(super) marks: Vec<Mark>,
}

/// One value for each of the two see-through parts of a mark.
#[derive(Clone, Debug, PartialEq)]
struct Layers<T> {
    fill: T,
    edge: T,
}

/// How a shape's marks look at rest and under the pointer.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    idle: Layers<UiColor>,
    pointed: Layers<UiColor>,
    /// How much larger the mark gets under the pointer.
    growth: Vec3,
    /// How solid the ghost of the piece gets.
    ghost_alpha: f32,
}

impl Look {
    fn of(shape: MarkShape, color: UiColor) -> Self {
        let edge = UiColor::WHITE.with_alpha(0.95);
        match shape {
            MarkShape::Corner => Self {
                idle: Layers {
                    fill: color.with_alpha(0.3),
                    edge: color.with_alpha(0.85),
                },
                pointed: Layers {
                    fill: color.with_alpha(0.38),
                    edge,
                },
                growth: vec3(1.6, 1.0, 1.6),
                ghost_alpha: 0.68,
            },
            MarkShape::Upgrade => Self {
                growth: vec3(1.14, 1.0, 1.14),
                ..Self::of(MarkShape::Corner, color)
            },
            MarkShape::Edge => Self {
                idle: Layers {
                    fill: color.with_alpha(0.55),
                    edge: color.with_alpha(0.85),
                },
                pointed: Layers {
                    fill: color.with_alpha(0.75),
                    edge,
                },
                // Longer and wider than the road, so its edge shows round the ghost.
                growth: vec3(1.5, 1.0, 1.8),
                ghost_alpha: 0.68,
            },
            MarkShape::Tile => Self {
                idle: Layers {
                    fill: color.with_alpha(0.025),
                    edge: color.with_alpha(0.6),
                },
                pointed: Layers {
                    fill: color.with_alpha(0.34),
                    edge,
                },
                growth: vec3(1.0, 1.0, 1.0),
                // The dark robber needs more to show on the washed tile.
                ghost_alpha: 0.88,
            },
        }
    }

    /// The colors of a mark that is `strength` of the way to being pointed at.
    fn at(&self, strength: f32) -> Layers<UiColor> {
        Layers {
            fill: self.idle.fill.lerp(self.pointed.fill, strength),
            edge: self.idle.edge.lerp(self.pointed.edge, strength),
        }
    }
}

/// How far one choice has brightened, from 0 at rest to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fade {
    choice: Option<Choice>,
    strength: f32,
}

/// The choice under the pointer brightening while the one the pointer left dims.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fades {
    pointed: Fade,
    left: Fade,
}

impl Fades {
    /// Moves the fades `seconds` on with the pointer over `choice`. A choice the pointer
    /// comes back to goes on from where it dimmed to.
    fn advance(&mut self, choice: Option<Choice>, seconds: f32) {
        if self.pointed.choice != choice {
            if self.pointed.choice.is_some() || self.left.choice == choice {
                std::mem::swap(&mut self.pointed, &mut self.left);
            }
            if self.pointed.choice != choice {
                self.pointed = Fade {
                    choice,
                    strength: 0.0,
                };
            }
        }
        let step = seconds.max(0.0) / FADE_SECONDS;
        if self.pointed.choice.is_some() {
            self.pointed.strength = (self.pointed.strength + step).min(1.0);
        }
        self.left.strength -= step;
        if self.left.strength <= 0.0 {
            self.left = Fade::default();
        }
    }

    /// Whether an overlay draws `choice` now, in place of its resting mark.
    fn cover(&self, choice: Choice) -> bool {
        [self.pointed.choice, self.left.choice].contains(&Some(choice))
    }
}

/// The marks of the current choices, if there are any, and what they are drawn with.
pub(super) struct Highlights {
    shapes: Shapes,
    idle: Layers<AssetHandle<Material>>,
    pointed: OverlayMaterials,
    left: OverlayMaterials,
    shown: Option<Shown>,
}

#[derive(Clone)]
struct OverlayMaterials {
    layers: Layers<AssetHandle<Material>>,
    ghost: AssetHandle<Material>,
}

impl OverlayMaterials {
    fn new(view: &BoardView<'_>, name: &str) -> ViewResult<Self> {
        Ok(Self {
            layers: see_through_layers(view, name)?,
            ghost: see_through(view, &format!("{name}_ghost"))?,
        })
    }
}

struct Shown {
    root: GameObject,
    look: Look,
    /// The base color of the piece the ghosts show.
    ghost_tint: [f32; 4],
    marks: Vec<ShownMark>,
    fades: Fades,
    pointed: Overlay,
    left: Overlay,
}

struct ShownMark {
    mark: Mark,
    object: GameObject,
}

/// The objects that draw one fading mark and the ghost of its piece.
struct Overlay {
    materials: OverlayMaterials,
    mark: GameObject,
    ghost: GameObject,
}

impl Highlights {
    pub(super) fn new(view: &BoardView<'_>) -> ViewResult<Self> {
        Ok(Self {
            shapes: Shapes::new(view)?,
            idle: see_through_layers(view, "idle")?,
            pointed: OverlayMaterials::new(view, "pointed")?,
            left: OverlayMaterials::new(view, "left")?,
            shown: None,
        })
    }

    /// Marks `choices` on the board in place of the ones shown before.
    pub(super) fn show(&mut self, view: &mut BoardView<'_>, choices: Option<Choices>) {
        if let Some(previous) = self.shown.take() {
            view.scene.delete(previous.root);
        }
        let Some(choices) = choices else {
            return;
        };
        let look = Look::of(choices.shape, choices.color);
        paint(&self.idle, &look.idle);
        let root = empty(view, "Choices".into());
        let mut view = BoardView {
            scene: view.scene,
            registries: view.registries,
            root,
        };
        let marks = self.place_marks(&mut view, &choices);
        let mut shown = Shown {
            root,
            look,
            ghost_tint: [1.0; 4],
            marks,
            fades: Fades::default(),
            pointed: self.overlay(&mut view, &choices, &self.pointed),
            left: self.overlay(&mut view, &choices, &self.left),
        };
        if let Some(piece) = choices.material.get_ref(view.registries) {
            shown.ghost_tint = base_color(&piece.read());
        }
        shown.draw(view.scene);
        self.shown = Some(shown);
    }

    fn place_marks(&self, view: &mut BoardView<'_>, choices: &Choices) -> Vec<ShownMark> {
        let meshes = self.shapes.of(choices.shape);
        let heights = Layers {
            fill: IDLE_FILL_HEIGHT,
            edge: IDLE_EDGE_HEIGHT,
        };
        let place = |mark: &Mark| {
            let object = place_layers(view, meshes, &self.idle, &heights);
            set_transform(view.scene, object, mark.place);
            ShownMark {
                mark: *mark,
                object,
            }
        };
        choices.marks.iter().map(place).collect()
    }

    fn overlay(
        &self,
        view: &mut BoardView<'_>,
        choices: &Choices,
        materials: &OverlayMaterials,
    ) -> Overlay {
        let heights = Layers {
            fill: POINTED_FILL_HEIGHT,
            edge: POINTED_EDGE_HEIGHT,
        };
        let meshes = self.shapes.of(choices.shape);
        if let Some(piece) = choices.material.get_ref(view.registries) {
            let mut ghost = piece.read().duplicate(view.registries);
            ghost.set_blend_mode(MaterialBlendMode::Alpha);
            *materials.ghost.write() = ghost;
        }
        Overlay {
            materials: materials.clone(),
            mark: place_layers(view, meshes, &materials.layers, &heights),
            ghost: view.place(
                choices.mesh.clone(),
                "Ghost".into(),
                Transform::default(),
                asset_ref(&materials.ghost),
            ),
        }
    }

    /// The marked choice under the pointer, whose ghost shows.
    pub(super) fn pointed(&self) -> Option<Choice> {
        self.shown.as_ref()?.fades.pointed.choice
    }

    /// Fades the marks `seconds` on with the pointer over `choice`. A choice that is not
    /// marked counts as none.
    pub(super) fn point_at(&mut self, scene: &mut Scene, choice: Option<Choice>, seconds: f32) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let choice = choice.filter(|choice| shown.mark(*choice).is_some());
        let before = shown.fades;
        shown.fades.advance(choice, seconds);
        if shown.fades != before {
            shown.draw(scene);
        }
    }
}

impl Shown {
    fn mark(&self, choice: Choice) -> Option<Mark> {
        let shown = self.marks.iter().find(|shown| shown.mark.choice == choice);
        shown.map(|shown| shown.mark)
    }

    /// Brings the objects and materials in step with the fades.
    fn draw(&self, scene: &mut Scene) {
        for shown in &self.marks {
            set_visible(scene, shown.object, !self.fades.cover(shown.mark.choice));
        }
        self.draw_overlay(scene, &self.pointed, self.fades.pointed);
        self.draw_overlay(scene, &self.left, self.fades.left);
    }

    fn draw_overlay(&self, scene: &mut Scene, overlay: &Overlay, fade: Fade) {
        let mark = fade.choice.and_then(|choice| self.mark(choice));
        set_visible(scene, overlay.mark, mark.is_some());
        set_visible(scene, overlay.ghost, mark.is_some());
        let Some(mark) = mark else {
            return;
        };
        let mut place = mark.place;
        place.scale = Vec3::from_element(1.0).lerp(&self.look.growth, fade.strength);
        set_transform(scene, overlay.mark, place);
        let mut piece = mark.piece;
        piece.position.y += GHOST_HEIGHT;
        set_transform(scene, overlay.ghost, piece);
        paint(&overlay.materials.layers, &self.look.at(fade.strength));
        let [r, g, b, _] = self.ghost_tint;
        let tint = [r, g, b, self.look.ghost_alpha * fade.strength];
        set_base_color(&overlay.materials.ghost, tint);
    }
}

/// An object holding a fill and an edge, each `heights` above it.
fn place_layers(
    view: &mut BoardView<'_>,
    meshes: &Layers<AssetRef<Mesh>>,
    materials: &Layers<AssetHandle<Material>>,
    heights: &Layers<f32>,
) -> GameObject {
    let object = empty(view, "Mark".into());
    let mut view = BoardView {
        scene: view.scene,
        registries: view.registries,
        root: object,
    };
    let mut place = |name: &str, mesh: &AssetRef<Mesh>, material, height| {
        let above = Transform::from_xyz(0.0, height - MARK_DEPTH, 0.0);
        view.place(mesh.clone(), name.into(), above, asset_ref(material));
    };
    place("Fill", &meshes.fill, &materials.fill, heights.fill);
    place("Edge", &meshes.edge, &materials.edge, heights.edge);
    object
}

fn empty(view: &mut BoardView<'_>, name: String) -> GameObject {
    view.scene.create(
        Some(ComponentID {
            name,
            ..Default::default()
        }),
        Some(view.root),
    )
}

pub(super) fn set_visible(scene: &mut Scene, object: GameObject, visible: bool) {
    scene.write_component::<ComponentID, _>(object, |id| id.visible = visible);
}

fn set_transform(scene: &mut Scene, object: GameObject, transform: Transform) {
    scene.write_component::<ComponentTransform, _>(object, |component| {
        component.transform = transform;
    });
}

fn see_through_layers(
    view: &BoardView<'_>,
    name: &str,
) -> ViewResult<Layers<AssetHandle<Material>>> {
    Ok(Layers {
        fill: see_through(view, &format!("{name}_fill"))?,
        edge: see_through(view, &format!("{name}_edge"))?,
    })
}

/// A matte alpha-blended material, colored once something is drawn with it.
fn see_through(view: &BoardView<'_>, name: &str) -> ViewResult<AssetHandle<Material>> {
    let assets = view.registries.assets();
    let mut material =
        Material::from_shader(view.registries, assets.load("engine/shaders/mesh/pbr")?);
    material.set_blend_mode(MaterialBlendMode::Alpha);
    material.set_variable("roughness", ShaderVariableValue::Float(1.0));
    Ok(assets.create_or_update(format!("catan/highlights/{name}"), material)?)
}

fn paint(materials: &Layers<AssetHandle<Material>>, colors: &Layers<UiColor>) {
    set_base_color(&materials.fill, linear(colors.fill));
    set_base_color(&materials.edge, linear(colors.edge));
}

fn base_color(material: &Material) -> [f32; 4] {
    let mut variables = material.variables.iter();
    match variables.find(|variable| variable.name == BASE_COLOR) {
        Some(variable) => match variable.value {
            ShaderVariableValue::Color(color) => color,
            _ => [1.0; 4],
        },
        None => [1.0; 4],
    }
}

fn set_base_color(material: &AssetHandle<Material>, color: [f32; 4]) {
    let value = ShaderVariableValue::Color(color);
    material.write().set_variable(BASE_COLOR, value);
}

/// `color` as the shader takes it: linear, with the alpha apart.
fn linear(color: UiColor) -> [f32; 4] {
    let [r, g, b, _] =
        egui::Rgba::from_srgba_unmultiplied(color.r, color.g, color.b, 255).to_array();
    [r, g, b, f32::from(color.a) / 255.0]
}

fn asset_ref(material: &AssetHandle<Material>) -> AssetRef<Material> {
    Some(material.clone()).into()
}

#[cfg(test)]
mod tests;
