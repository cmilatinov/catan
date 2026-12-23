//! The table camera: orbits the table centre with a right-drag, moves over the table with a
//! middle-drag and zooms with the scroll wheel, never dipping under the table. Behind the menu it drifts slowly
//! from side to side, and eases back once a game starts.

use std::f32::consts::TAU;

use calyx_engine::component::{component, ComponentEventContext, ComponentUpdate, HookTarget};
use calyx_engine::input::Input;
use calyx_engine::math::Transform;
use calyx_engine::resource::Resources;
use egui::{PointerButton, Vec2};
use nalgebra::UnitQuaternion;
use nalgebra_glm::{vec3, Vec3};

/// How far the camera drifts to either side behind the menu, in degrees.
const DRIFT_REACH: f32 = 25.0;
/// The seconds the drift takes to both sides and back.
const DRIFT_PERIOD: f32 = 75.0;
/// How fast the camera closes in on the drift, and on its place once the drift stops: the
/// time constant is its inverse, in seconds.
const DRIFT_EASE_RATE: f32 = 4.0;
/// The drift, in degrees, below which the camera counts as back in place.
const DRIFT_SETTLED: f32 = 0.01;

/// The step aside, in view widths, below which the camera counts as back in place.
const ASIDE_SETTLED: f32 = 0.0001;

/// How much further a drag up or down moves the view than one sideways, at most. The flatter the
/// camera looks, the further away the table under the pointer is.
const MAX_PAN_STRETCH: f32 = 2.0;

/// Places its object, a camera, on a sphere around `target`, facing it.
/// Yaw and pitch say where on the sphere, and `distance` its radius. In play,
/// dragging with the right mouse button turns the camera around the target
/// and scrolling moves it nearer or farther, within the limits below. Dragging with the
/// middle button moves the point it turns around over the table.
#[component(uuid = "3f6d2a8e-7b41-4c9e-9a15-d0e8b6c4f217", hooks(Update))]
#[derive(Clone)]
#[reflect_attr(name = "Orbit Camera")]
#[serde(default)]
pub struct ComponentOrbitCamera {
    /// World point the camera orbits and looks at: the table centre.
    pub target: Vec3,
    /// Turn about the vertical axis, in degrees. At 0 the camera sits on
    /// the target's -Z side, looking towards +Z.
    #[reflect_attr(speed = 0.5)]
    pub yaw: f32,
    /// Elevation above the target's horizontal plane, in degrees.
    #[reflect_attr(speed = 0.5)]
    pub pitch: f32,
    /// Distance from the target, in metres.
    #[reflect_attr(min = 0.0, speed = 0.1)]
    pub distance: f32,
    /// Lowest pitch, in degrees; above 0 keeps the camera over the table.
    #[reflect_attr(speed = 0.5)]
    pub min_pitch: f32,
    /// Highest pitch, in degrees; below 90 keeps the view upright.
    #[reflect_attr(speed = 0.5)]
    pub max_pitch: f32,
    /// Nearest the scroll wheel brings the camera, in metres.
    #[reflect_attr(min = 0.0, speed = 0.1)]
    pub min_distance: f32,
    /// Farthest the scroll wheel takes the camera, in metres.
    #[reflect_attr(min = 0.0, speed = 0.1)]
    pub max_distance: f32,
    /// Degrees turned per point of drag.
    #[reflect_attr(min = 0.0, speed = 0.01)]
    pub orbit_sensitivity: f32,
    /// Share of the distance each point of scroll zooms by: scrolling up
    /// zooms in.
    #[reflect_attr(min = 0.0, speed = 0.0001)]
    pub zoom_sensitivity: f32,
    /// How far a drag as long as the view is wide moves the view over the table, as a share of
    /// the distance. The table keeps up with the pointer when this is the width of the view a
    /// metre away.
    #[reflect_attr(min = 0.0, speed = 0.01)]
    pub pan_sensitivity: f32,
    /// Farthest the view moves away from `target`, in metres.
    #[reflect_attr(min = 0.0, speed = 0.1)]
    pub max_pan: f32,
    /// How far the view has moved over the table, away from `target`.
    #[serde(skip)]
    #[reflect_skip]
    pan: Vec3,
    /// Whether the camera drifts from side to side on its own, as behind the menu.
    #[serde(skip)]
    #[reflect_skip]
    pub drifting: bool,
    /// Whether the scroll wheel does something else now, such as scrolling the chat.
    #[serde(skip)]
    #[reflect_skip]
    pub zoom_held: bool,
    /// How far right of the middle the target is to be drawn, in view widths, so a panel on
    /// the left leaves it in sight.
    #[serde(skip)]
    #[reflect_skip]
    pub aside: f32,
    /// How far aside it is drawn now, on its way to `aside`.
    #[serde(skip)]
    #[reflect_skip]
    drawn_aside: f32,
    /// How long the camera has drifted, in seconds.
    #[serde(skip)]
    #[reflect_skip]
    drifted_for: f32,
    /// How far the drift has turned the camera away from `yaw`, in degrees. It stays
    /// apart from `yaw`, so the camera returns to where it was.
    #[serde(skip)]
    #[reflect_skip]
    drift: f32,
}

impl Default for ComponentOrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::zeros(),
            yaw: 90.0,
            pitch: 45.0,
            distance: 30.0,
            min_pitch: 10.0,
            max_pitch: 85.0,
            min_distance: 8.0,
            max_distance: 60.0,
            orbit_sensitivity: 0.3,
            zoom_sensitivity: 0.002,
            pan_sensitivity: 0.97,
            max_pan: 7.0,
            pan: Vec3::zeros(),
            drifting: false,
            zoom_held: false,
            aside: 0.0,
            drawn_aside: 0.0,
            drifted_for: 0.0,
            drift: 0.0,
        }
    }
}

impl ComponentUpdate for ComponentOrbitCamera {
    fn update(
        this: HookTarget<Self>,
        ComponentEventContext {
            scene, game_object, ..
        }: ComponentEventContext,
        resources: &mut Resources,
        input: &Input,
    ) {
        let drag = input
            .drag_delta(PointerButton::Secondary)
            .unwrap_or(Vec2::ZERO);
        let pan = pan_drag(input);
        let scroll = input.scroll_delta().y;
        let Some(transform) = this.write(scene, |rig| {
            rig.orbit(drag.x, drag.y);
            rig.pan(pan.x, pan.y);
            if !rig.zoom_held {
                rig.zoom(scroll);
            }
            rig.advance_drift(resources.time.delta_time);
            rig.step_aside(resources.time.delta_time);
            rig.camera_transform()
        }) else {
            return;
        };
        scene.set_world_transform(game_object, transform.matrix());
    }
}

/// How far the middle button dragged this frame, in view widths.
fn pan_drag(input: &Input) -> Vec2 {
    let drag = input.drag_delta(PointerButton::Middle);
    drag.zip(input.surface_rect())
        .map_or(Vec2::ZERO, |(drag, surface)| {
            drag / surface.width().max(1.0)
        })
}

impl ComponentOrbitCamera {
    /// Turns the camera by a drag of `dx` and `dy` points: dragging right
    /// turns it left around the target, dragging down raises it. Pitch stays
    /// within its limits.
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw - dx * self.orbit_sensitivity).rem_euclid(360.0);
        self.pitch = self.clamp_pitch(self.pitch + dy * self.orbit_sensitivity);
    }

    /// Zooms by `scroll` points: positive moves the camera nearer. Distance
    /// stays within its limits.
    pub fn zoom(&mut self, scroll: f32) {
        let scaled = self.distance * (-scroll * self.zoom_sensitivity).exp();
        self.distance = self.clamp_distance(scaled);
    }

    /// Moves the view over the table by a drag of `dx` and `dy` view widths, so the table goes
    /// with the pointer. It stays within `max_pan` of the target. A drifting camera keeps to
    /// the target.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        if self.drifting {
            return;
        }
        let (sin, cos) = self.drawn_yaw().to_radians().sin_cos();
        let (right, ahead) = (vec3(cos, 0.0, -sin), vec3(sin, 0.0, cos));
        let slant = self.clamp_pitch(self.pitch).to_radians().sin();
        let stretch = (1.0 / slant).min(MAX_PAN_STRETCH);
        let reach = self.clamp_distance(self.distance) * self.pan_sensitivity;
        let pan = self.pan + (ahead * (dy * stretch) - right * dx) * reach;
        let limit = self.max_pan.max(0.0);
        self.pan = pan * (limit / pan.magnitude().max(limit).max(f32::EPSILON));
    }

    /// The point the camera looks at and turns around: the target, moved by the pan.
    fn focus(&self) -> Vec3 {
        self.target + self.pan
    }

    /// Carries the drift on by `seconds`: slowly from side to side around the target while
    /// `drifting`, and otherwise back to `yaw`.
    pub fn advance_drift(&mut self, seconds: f32) {
        let goal = if self.drifting {
            self.pan *= (-DRIFT_EASE_RATE * seconds).exp();
            self.drifted_for = (self.drifted_for + seconds) % DRIFT_PERIOD;
            DRIFT_REACH * (TAU * self.drifted_for / DRIFT_PERIOD).sin()
        } else {
            self.drifted_for = 0.0;
            0.0
        };
        self.drift = goal + (self.drift - goal) * (-DRIFT_EASE_RATE * seconds).exp();
        if !self.drifting && self.drift.abs() < DRIFT_SETTLED {
            self.drift = 0.0;
        }
    }

    /// Eases the target towards where `aside` wants it drawn.
    fn step_aside(&mut self, seconds: f32) {
        let left = (self.drawn_aside - self.aside) * (-DRIFT_EASE_RATE * seconds).exp();
        let settled = left.abs() < ASIDE_SETTLED;
        self.drawn_aside = self.aside + if settled { 0.0 } else { left };
    }

    /// Whether neither the drift nor a step aside moves the camera now.
    #[cfg(test)]
    pub(crate) fn rests(&self) -> bool {
        !self.drifting && self.drift == 0.0 && self.drawn_aside == self.aside
    }

    /// The yaw the camera is drawn at: `yaw`, turned by the drift.
    fn drawn_yaw(&self) -> f32 {
        self.yaw + self.drift
    }

    /// `pitch` within the pitch limits.
    pub fn clamp_pitch(&self, pitch: f32) -> f32 {
        let low = self.min_pitch.clamp(0.0, 89.0);
        pitch.clamp(low, self.max_pitch.clamp(low, 89.0))
    }

    /// `distance` within the distance limits.
    pub fn clamp_distance(&self, distance: f32) -> f32 {
        let near = self.min_distance.max(0.01);
        distance.clamp(near, self.max_distance.max(near))
    }

    /// The camera's position: on the sphere around the point it looks at, with the
    /// pitch and distance clamped, and then as far left as it draws the target aside.
    pub fn camera_position(&self) -> Vec3 {
        let yaw = self.drawn_yaw().to_radians();
        let pitch = self.clamp_pitch(self.pitch).to_radians();
        let distance = self.clamp_distance(self.distance);
        let back = vec3(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        let left = vec3(-yaw.cos(), 0.0, yaw.sin());
        let aside = left * (self.drawn_aside * distance * self.pan_sensitivity);
        self.focus() + back * distance + aside
    }

    /// The camera's transform: at [`Self::camera_position`], its forward
    /// (+Z) axis on the point it looks at, or beside it while that is drawn aside, and its up
    /// axis upright.
    pub fn camera_transform(&self) -> Transform {
        let pitch = self.clamp_pitch(self.pitch).to_radians();
        Transform::from_components(
            self.camera_position(),
            UnitQuaternion::from_euler_angles(pitch, self.drawn_yaw().to_radians(), 0.0),
            vec3(1.0, 1.0, 1.0),
        )
    }
}

#[cfg(test)]
mod tests;
