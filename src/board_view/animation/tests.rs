use super::*;
use crate::rules::DevelopmentCard;

const EPSILON: f32 = 1e-4;

fn granted(player: u32, resource: Resource, count: u32) -> Event {
    Event::ResourceGranted {
        player: PlayerId(player),
        resource,
        count,
        tile: TileId::from_index(3),
    }
}

fn card(resource: Resource, copy: u32) -> CardId {
    CardId {
        face: CardFace::Resource(resource),
        copy,
    }
}

fn landing() -> CardPose {
    CardPose {
        rect: UiRect::from_min_size(UiPoint::new(800.0, 850.0), UiSize::new(170.0, 200.0)),
        rotation: 0.1,
    }
}

#[test]
fn every_easing_starts_at_zero_ends_at_one_and_clamps_outside() {
    for curve in [ease::out_cubic, ease::in_out_cubic, ease::out_bounce] {
        assert!(curve(0.0).abs() < EPSILON);
        assert!((curve(1.0) - 1.0).abs() < EPSILON);
        assert!(curve(-1.0).abs() < EPSILON, "clamped below");
        assert!((curve(2.0) - 1.0).abs() < EPSILON, "clamped above");
    }
}

#[test]
fn smooth_easings_never_go_back_and_bounce_stays_in_range() {
    let steps: Vec<f32> = (0..=100).map(|step| step as f32 / 100.0).collect();
    for curve in [ease::out_cubic, ease::in_out_cubic] {
        for pair in steps.windows(2) {
            assert!(curve(pair[1]) >= curve(pair[0]), "monotonic at {}", pair[0]);
        }
    }
    assert!(steps
        .iter()
        .all(|&step| (0.0..=1.0 + EPSILON).contains(&ease::out_bounce(step))));
    assert!(ease::out_cubic(0.5) > 0.5, "ease out is ahead at half time");
    assert!((ease::in_out_cubic(0.5) - 0.5).abs() < EPSILON);
}

#[test]
fn a_tween_waits_for_its_delay_then_runs_to_completion() {
    let mut tween = Tween::delayed(0.5, 1.0);
    tween.advance(0.25);
    assert!(!tween.started());
    assert_eq!(tween.progress(), 0.0);
    tween.advance(0.75);
    assert!(tween.started());
    assert!((tween.progress() - 0.5).abs() < EPSILON);
    assert!(!tween.finished());
    tween.advance(0.5);
    assert!(tween.finished());
    assert_eq!(tween.progress(), 1.0);
    tween.advance(10.0);
    assert_eq!(tween.progress(), 1.0, "stays complete");
}

#[test]
fn each_granted_card_flies_one_after_the_other_and_lands() {
    let mut flights = Flights::default();
    flights.start(&[
        granted(0, Resource::Wood, 2),
        Event::DiceRolled {
            player: PlayerId(0),
            dice: crate::rules::Dice {
                first: 3,
                second: 5,
            },
        },
        granted(1, Resource::Stone, 1),
    ]);
    assert_eq!(flights.arriving(PlayerId(0)).wood, 2);
    assert_eq!(flights.arriving(PlayerId(1)).stone, 1);
    assert_eq!(
        flights.airborne().count(),
        1,
        "only the first takes off at once"
    );
    flights.advance(FLIGHT_STAGGER * 2.0);
    assert_eq!(flights.airborne().count(), 3);
    flights.advance(FLIGHT_SECONDS);
    assert!(flights.airborne().next().is_none(), "every card landed");
    assert_eq!(flights.arriving(PlayerId(0)), ResourceCounts::default());
}

#[test]
fn a_flight_goes_to_the_hand_of_the_player_at_the_screen_and_the_scoreboard_otherwise() {
    let mut flights = Flights::default();
    flights.start(&[granted(2, Resource::Sheep, 1)]);
    let flight = *flights.airborne().next().unwrap();
    assert_eq!(flight.destination(PlayerId(2)), Destination::Hand);
    assert_eq!(flight.destination(PlayerId(0)), Destination::Scoreboard);
}

#[test]
fn arriving_cards_take_the_last_copies_of_their_resource_in_take_off_order() {
    let mut flights = Flights::default();
    flights.start(&[granted(0, Resource::Wheat, 2)]);
    let hand = ResourceCounts {
        wheat: 3,
        ..ResourceCounts::default()
    };
    let landings: Vec<CardId> = flights
        .flights
        .iter()
        .map(|flight| flights.landing_card(flight, &hand))
        .collect();
    assert_eq!(
        landings,
        [card(Resource::Wheat, 1), card(Resource::Wheat, 2)]
    );
    let arriving = flights.arriving(PlayerId(0));
    assert!(!in_flight(card(Resource::Wheat, 0), &hand, &arriving));
    assert!(in_flight(card(Resource::Wheat, 1), &hand, &arriving));
    assert!(in_flight(card(Resource::Wheat, 2), &hand, &arriving));
    let knight = CardId {
        face: CardFace::Development(DevelopmentCard::Knight),
        copy: 0,
    };
    assert!(!in_flight(knight, &hand, &arriving));
}

#[test]
fn a_flying_card_takes_off_small_at_its_tile_and_lands_exactly_on_its_place() {
    let from = UiPoint::new(960.0, 400.0);
    let start = flight_pose(from, landing(), 0.0);
    assert!((centre(start.rect).x - from.x).abs() < EPSILON);
    assert!((centre(start.rect).y - from.y).abs() < EPSILON);
    assert!(start.rect.width() < landing().rect.width());
    let end = flight_pose(from, landing(), 1.0);
    assert_eq!(end, landing());
}

#[test]
fn a_flying_card_arcs_above_the_straight_line() {
    let from = UiPoint::new(960.0, 400.0);
    let middle = flight_pose(from, landing(), 0.5);
    let straight_y = (from.y + centre(landing().rect).y) * 0.5;
    assert!(centre(middle.rect).y < straight_y - 1.0);
}

#[test]
fn a_piece_drops_from_above_and_comes_to_rest_on_its_spot() {
    let rest = Transform::from_xyz(1.0, 0.1, -2.0);
    let mut drop = PieceDrop::new(rest);
    assert!((drop.pose().position.y - (0.1 + DROP_HEIGHT)).abs() < EPSILON);
    drop.tween.advance(DROP_SECONDS * 0.5);
    let falling = drop.pose().position;
    assert!(falling.y > 0.1 && falling.y < 0.1 + DROP_HEIGHT);
    assert_eq!((falling.x, falling.z), (1.0, -2.0), "it only falls");
    drop.tween.advance(DROP_SECONDS);
    assert!(drop.tween.finished());
    assert!((drop.pose().position.y - 0.1).abs() < EPSILON);
}

#[test]
fn a_point_ahead_of_the_camera_projects_to_the_middle_of_the_screen() {
    let camera = Camera::default();
    let viewport = UiSize::new(1920.0, 1080.0);
    let at = screen_point(
        &camera,
        &Transform::default(),
        Vec3::new(0.0, 0.0, 5.0),
        viewport,
    );
    let at = at.expect("in front of the camera");
    assert!((at.x - 960.0).abs() < 0.5 && (at.y - 540.0).abs() < 0.5);
    let up = screen_point(
        &camera,
        &Transform::default(),
        Vec3::new(0.0, 1.0, 5.0),
        viewport,
    );
    assert!(up.unwrap().y < 540.0, "up is towards the top of the screen");
    let behind = screen_point(
        &camera,
        &Transform::default(),
        Vec3::new(0.0, 0.0, -5.0),
        viewport,
    );
    assert_eq!(behind, None);
}
