use super::{pan_drag, ComponentOrbitCamera};
use calyx_engine::input::{Input, InputState};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, Vec2};
use nalgebra_glm::{vec3, Vec3};

const EPS: f32 = 1e-4;

fn rig() -> ComponentOrbitCamera {
    ComponentOrbitCamera {
        target: vec3(1.0, 2.0, 3.0),
        yaw: 0.0,
        pitch: 45.0,
        distance: 10.0,
        min_pitch: 10.0,
        max_pitch: 80.0,
        min_distance: 5.0,
        max_distance: 20.0,
        orbit_sensitivity: 0.5,
        zoom_sensitivity: 0.01,
        ..Default::default()
    }
}

fn assert_close(a: Vec3, b: Vec3) {
    assert!((a - b).magnitude() < EPS, "{a:?} != {b:?}");
}

#[test]
fn camera_sits_at_distance_from_target() {
    let mut rig = rig();
    for (yaw, pitch) in [(0.0, 45.0), (90.0, 20.0), (233.0, 70.0)] {
        rig.yaw = yaw;
        rig.pitch = pitch;
        let offset = rig.camera_position() - rig.target;
        assert!((offset.magnitude() - 10.0).abs() < EPS);
        let elevation = (offset.y / offset.magnitude()).asin().to_degrees();
        assert!((elevation - pitch).abs() < 1e-3);
    }
}

#[test]
fn yaw_zero_puts_camera_on_negative_z() {
    let rig = rig();
    let offset = rig.camera_position() - rig.target;
    let h = 10.0 * 45f32.to_radians().cos();
    assert_close(offset, vec3(0.0, h, -h));
}

#[test]
fn camera_faces_target_upright() {
    let mut rig = rig();
    for (yaw, pitch) in [(0.0, 45.0), (90.0, 15.0), (300.0, 75.0)] {
        rig.yaw = yaw;
        rig.pitch = pitch;
        let transform = rig.camera_transform();
        let to_target = (rig.target - transform.position).normalize();
        assert_close(transform.forward(), to_target);
        assert!(transform.up().y > 0.0);
        assert!(transform.right().y.abs() < EPS);
    }
}

#[test]
fn drag_turns_yaw_and_pitch() {
    let mut rig = rig();
    rig.orbit(20.0, 10.0);
    assert!((rig.yaw - 350.0).abs() < EPS);
    assert!((rig.pitch - 50.0).abs() < EPS);
    rig.orbit(-40.0, 0.0);
    assert!((rig.yaw - 10.0).abs() < EPS);
}

#[test]
fn pitch_is_clamped_above_the_table() {
    let mut rig = rig();
    rig.orbit(0.0, -1000.0);
    assert_eq!(rig.pitch, 10.0);
    assert!(rig.camera_position().y > rig.target.y);
    rig.orbit(0.0, 1000.0);
    assert_eq!(rig.pitch, 80.0);
}

#[test]
fn pitch_limits_never_go_below_the_table_or_over_the_top() {
    let mut rig = rig();
    rig.min_pitch = -30.0;
    rig.max_pitch = 120.0;
    assert_eq!(rig.clamp_pitch(-50.0), 0.0);
    assert_eq!(rig.clamp_pitch(100.0), 89.0);
}

#[test]
fn scroll_up_zooms_in_and_down_zooms_out() {
    let mut rig = rig();
    rig.zoom(10.0);
    assert!(rig.distance < 10.0);
    rig.zoom(-20.0);
    assert!(rig.distance > 10.0);
}

#[test]
fn zoom_is_symmetric() {
    let mut rig = rig();
    rig.zoom(30.0);
    rig.zoom(-30.0);
    assert!((rig.distance - 10.0).abs() < EPS);
}

#[test]
fn zoom_is_clamped() {
    let mut rig = rig();
    rig.zoom(10_000.0);
    assert_eq!(rig.distance, 5.0);
    rig.zoom(-10_000.0);
    assert_eq!(rig.distance, 20.0);
}

#[test]
fn position_clamps_out_of_range_fields() {
    let mut rig = rig();
    rig.pitch = -45.0;
    rig.distance = 100.0;
    let offset = rig.camera_position() - rig.target;
    assert!((offset.magnitude() - 20.0).abs() < EPS);
    assert!(offset.y > 0.0);
}

#[test]
fn the_drift_turns_the_camera_and_eases_back_to_where_it_was() {
    let mut rig = rig();
    let home = rig.camera_position();
    rig.drifting = true;
    for _ in 0..200 {
        rig.advance_drift(0.1);
    }
    assert!((rig.camera_position() - home).magnitude() > 1.0);
    let to_target = (rig.target - rig.camera_position()).normalize();
    assert_close(rig.camera_transform().forward(), to_target);

    rig.drifting = false;
    for _ in 0..30 {
        rig.advance_drift(0.1);
    }
    assert_eq!(rig.camera_position(), home);
}

#[test]
fn the_drift_stays_near_where_the_camera_was() {
    let mut rig = rig();
    rig.drifting = true;
    let mut turns = Vec::new();
    for _ in 0..1000 {
        rig.advance_drift(0.1);
        turns.push(rig.drift);
    }
    assert!(turns.iter().all(|turn| turn.abs() <= super::DRIFT_REACH));
    assert!(turns.iter().any(|&turn| turn > 20.0));
    assert!(turns.iter().any(|&turn| turn < -20.0));
}

#[test]
fn a_pan_moves_the_view_with_the_pointer_and_leaves_the_angle_alone() {
    let mut rig = rig();
    let before = rig.camera_transform();
    // At yaw 0 the camera looks along +Z, so the table goes right when the view goes left.
    rig.pan(0.1, 0.0);
    let moved = rig.camera_position() - before.position;
    let right = before.right();
    assert_close(moved, right * -(0.1 * 10.0 * rig.pan_sensitivity));
    assert_close(rig.camera_transform().forward(), before.forward());

    // Dragging down brings the far side of the table nearer.
    let sideways = rig.camera_position();
    rig.pan(0.0, 0.1);
    let moved = rig.camera_position() - sideways;
    assert!(moved.z > 0.0 && moved.x.abs() < EPS && moved.y.abs() < EPS);
}

#[test]
fn a_target_drawn_aside_moves_the_camera_left_and_eases_back() {
    let mut rig = rig();
    let home = rig.camera_transform();
    rig.aside = 0.1;
    for _ in 0..200 {
        rig.step_aside(0.05);
    }
    let moved = rig.camera_position() - home.position;
    assert_close(moved, home.right() * -(0.1 * 10.0 * rig.pan_sensitivity));
    assert_close(rig.camera_transform().forward(), home.forward());
    rig.aside = 0.0;
    for _ in 0..200 {
        rig.step_aside(0.05);
    }
    assert_eq!(rig.camera_position(), home.position);
}

#[test]
fn a_pan_stays_within_its_limit() {
    let mut rig = rig();
    rig.max_pan = 3.0;
    for _ in 0..20 {
        rig.pan(0.5, -0.5);
    }
    assert!((rig.pan.magnitude() - 3.0).abs() < EPS);
    rig.pan(-0.1, 0.0);
    assert!(rig.pan.magnitude() < 3.0, "it comes back at once");
}

#[test]
fn a_zoom_keeps_the_point_the_camera_looks_at() {
    let mut rig = rig();
    rig.pan(0.1, 0.2);
    let focus = rig.focus();
    rig.zoom(40.0);
    assert_close(rig.focus(), focus);
}

#[test]
fn a_drifting_camera_returns_to_the_target() {
    let mut rig = rig();
    rig.pan(0.2, 0.2);
    rig.drifting = true;
    rig.pan(0.2, 0.2);
    for _ in 0..200 {
        rig.advance_drift(0.05);
    }
    assert!(rig.pan.magnitude() < EPS);
}

#[test]
fn only_the_middle_button_pans() {
    for (button, pans) in [
        (PointerButton::Middle, true),
        (PointerButton::Secondary, false),
        (PointerButton::Primary, false),
    ] {
        let context = egui::Context::default();
        let mut state = InputState::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0));
        let mut frame = |event: Event| {
            context.begin_pass(RawInput {
                screen_rect: Some(screen),
                events: vec![event],
                ..Default::default()
            });
            let panned = egui::CentralPanel::default().show(&context, |ui| {
                let surface = ui.interact(screen, ui.id().with("game"), Sense::click_and_drag());
                pan_drag(&Input::from_ctx(&context, Some(&surface), &mut state, true))
            });
            let _ = context.end_pass();
            panned.inner
        };
        let start = Pos2::new(50.0, 50.0);
        frame(Event::PointerMoved(start));
        frame(Event::PointerButton {
            pos: start,
            button,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        frame(Event::PointerMoved(Pos2::new(70.0, 50.0)));
        let panned = frame(Event::PointerMoved(Pos2::new(90.0, 60.0)));
        let expected = if pans {
            Vec2::new(0.1, 0.05)
        } else {
            Vec2::ZERO
        };
        assert!((panned - expected).length() < EPS, "{button:?}: {panned:?}");
    }
}
