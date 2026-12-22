use super::*;

const KIND: SpringKind = SpringKind::new(320.0, 27.0);

fn still(at: f32) -> SpringTarget {
    SpringTarget { at, speed: 0.0 }
}

/// `spring` after `seconds` towards a still target at `at`, in frames of `rate` a second.
fn after(mut spring: Spring, at: f32, seconds: f32, rate: u32) -> Spring {
    let frames = (seconds * rate as f32).round() as u32;
    for _ in 0..frames {
        spring.advance(KIND, still(at), 1.0 / rate as f32);
    }
    spring
}

#[test]
fn it_settles_on_its_target_after_a_small_overshoot() {
    let mut spring = Spring::at_rest(0.0);
    let mut highest = 0.0_f32;
    for _ in 0..120 {
        spring.advance(KIND, still(100.0), 1.0 / 120.0);
        highest = highest.max(spring.value);
    }
    assert!((spring.value - 100.0).abs() < 0.01);
    assert!(spring.speed.abs() < 0.1);
    assert!(highest > 101.0 && highest < 105.0, "swung to {highest}");
}

#[test]
fn it_moves_the_same_at_any_frame_rate() {
    for seconds in [0.1, 0.2, 0.5] {
        let slow = after(Spring::at_rest(0.0), 100.0, seconds, 30);
        let fast = after(Spring::at_rest(0.0), 100.0, seconds, 144 * 5);
        assert!((slow.value - fast.value).abs() < 0.05, "{slow:?} {fast:?}");
        assert!((slow.speed - fast.speed).abs() < 1.0, "{slow:?} {fast:?}");
    }
}

#[test]
fn it_follows_a_moving_target_the_same_at_any_frame_rate() {
    let follow = |rate: u32| {
        let mut spring = Spring::at_rest(0.0);
        for frame in 1..=rate / 2 {
            let target = SpringTarget {
                at: 600.0 * frame as f32 / rate as f32,
                speed: 600.0,
            };
            spring.advance(KIND, target, 1.0 / rate as f32);
        }
        spring.value
    };
    assert!((follow(30) - follow(144)).abs() < 0.1);
}

#[test]
fn a_new_target_keeps_the_speed_it_has() {
    let moving = after(Spring::at_rest(0.0), 100.0, 0.05, 120);
    let mut turned = moving;
    turned.advance(KIND, still(0.0), 0.001);
    assert!(turned.value > moving.value, "it still moves up at first");
    assert!((turned.speed - moving.speed).abs() < moving.speed * 0.1);
    let settled = after(turned, 0.0, 1.0, 120);
    assert!(settled.value.abs() < 0.01);
}

#[test]
fn a_long_frame_does_not_throw_it_off() {
    let mut spring = Spring::at_rest(0.0);
    spring.advance(KIND, still(100.0), 5.0);
    assert!((spring.value - 100.0).abs() < 0.01);
}
