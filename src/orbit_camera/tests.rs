use super::ComponentOrbitCamera;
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
