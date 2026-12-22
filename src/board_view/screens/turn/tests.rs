use super::*;
use crate::board_view::test_games::{after_setup, play_until};

#[test]
fn dice_show_only_once_the_active_player_rolled() {
    let state = after_setup(7);
    assert_eq!(rolled_this_turn(&state), None);
    let rolled = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    assert_eq!(rolled_this_turn(&rolled), rolled.last_roll());
    assert!(status(&rolled, idle(None)).starts_with("Rolled "));
}

#[test]
fn status_names_the_next_step() {
    let state = after_setup(7);
    assert_eq!(status(&state, idle(None)), "Roll the dice");
    let main = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    assert!(status(&main, idle(Some(Placement::City))).ends_with(" · Place the city"));
}

#[test]
fn the_robber_move_asks_for_a_tile() {
    let moving = play_until(after_setup(7), |state| {
        state.phase() == Phase::Robber(RobberStep::Move)
    })
    .expect("a 7 within 500 turns");
    assert_eq!(status(&moving, idle(None)), "Move the robber");
}

fn viewport(width: f32, height: f32) -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height))
}

/// Whether the two rects share any space.
fn overlap(one: UiRect, other: UiRect) -> bool {
    one.min.x < other.max.x
        && other.min.x < one.max.x
        && one.min.y < other.max.y
        && other.min.y < one.max.y
}

#[test]
fn the_phase_button_is_alone_in_the_bottom_right() {
    let phase = phase_rect(viewport(1920.0, 1080.0));
    assert_eq!(phase.max, UiPoint::new(1920.0 - MARGIN, 1080.0 - MARGIN));
    assert_eq!(phase.size(), UiSize::new(PHASE_WIDTH, PHASE_HEIGHT));
}

#[test]
fn the_hud_parts_and_the_hand_keep_clear_of_each_other() {
    let state = after_setup(7);
    let sizes = [viewport(1920.0, 1080.0), viewport(1280.0, 720.0)];
    for viewport in sizes {
        let scale = hud_scale(viewport);
        let prompt = scaled(prompt_area(viewport), scale);
        let trade = action_column::item_rect(viewport, ColumnItem::Trade);
        assert!(trade.max.y < prompt.min.y);
        assert!(!overlap(prompt, scaled(phase_rect(viewport), scale)));
        let hand = hand_layout(&state, LocalSeat::HotSeat, viewport, None);
        let held = state.player(state.active_player()).hand.total();
        assert_eq!(hand.cards.len(), held as usize);
        assert!(hand.cards.iter().all(|card| !overlap(card.rect, prompt)));
    }
}

#[test]
fn a_click_on_any_hud_part_is_not_a_board_pick() {
    let state = after_setup(7);
    let viewport = viewport(1920.0, 1080.0);
    let parts = [
        scoreboard_rect(viewport, &state),
        action_column::item_rect(viewport, ColumnItem::Trade),
        phase_rect(viewport),
        prompt_area(viewport),
        hand_layout(&state, LocalSeat::HotSeat, viewport, None).cards[0].rect,
    ];
    for part in parts {
        let middle = UiPoint::new(
            (part.min.x + part.max.x) * 0.5,
            (part.min.y + part.max.y) * 0.5,
        );
        assert!(
            on_hud(viewport, &state, LocalSeat::HotSeat, middle),
            "{part:?} lets clicks through"
        );
    }
    assert!(!on_hud(
        viewport,
        &state,
        LocalSeat::HotSeat,
        UiPoint::new(960.0, 540.0)
    ));
}

#[test]
fn the_prompt_box_follows_its_text_and_ends_with_the_phase_button() {
    let viewport = viewport(1920.0, 1080.0);
    let phase = phase_rect(viewport);
    let short = prompt_rect(viewport, "Rolled 8");
    assert_eq!(short.width(), phase.width());
    let long = prompt_rect(viewport, "Rolled 7 · Players 2, 3, 4 discard");
    assert!(long.width() > short.width() && long.width() < PROMPT_MAX_WIDTH);
    let longest = prompt_rect(viewport, &"a".repeat(200));
    assert_eq!(longest.width(), PROMPT_MAX_WIDTH);
    for rect in [short, long, longest] {
        assert_eq!(rect.max.x, phase.max.x);
        assert!(rect.max.y < phase.min.y);
    }
}

/// The view with no dice tumbling and `build` picked.
fn idle(build: Option<Placement>) -> TurnView {
    TurnView {
        seat: LocalSeat::HotSeat,
        build,
        tumbling: false,
        hovered: None,
        spot: None,
        arriving: ResourceCounts::default(),
        drag: CardDrag::default(),
    }
}

#[test]
fn the_roll_waits_while_the_dice_tumble() {
    let state = after_setup(7);
    let tumbling = TurnView {
        seat: LocalSeat::HotSeat,
        build: None,
        tumbling: true,
        hovered: None,
        spot: None,
        arriving: ResourceCounts::default(),
        drag: CardDrag::default(),
    };
    assert_eq!(status(&state, tumbling), "Rolling…");
}

#[test]
fn the_phase_button_rolls_then_ends_the_turn() {
    let state = after_setup(7);
    assert_eq!(
        phase_button(&state, false),
        PhaseButton {
            label: "Roll",
            command: Some(TurnCommand::Roll),
        }
    );
    assert_eq!(
        phase_button(&state, true),
        PhaseButton {
            label: "Rolling…",
            command: None,
        }
    );
    let main = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    assert_eq!(
        phase_button(&main, false),
        PhaseButton {
            label: "End turn",
            command: Some(TurnCommand::EndTurn),
        }
    );
}

#[test]
fn the_phase_button_waits_out_the_robber() {
    let moving = play_until(after_setup(7), |state| {
        state.phase() == Phase::Robber(RobberStep::Move)
    })
    .expect("a 7 within 500 turns");
    assert_eq!(
        phase_button(&moving, false),
        PhaseButton {
            label: "End turn",
            command: None,
        }
    );
}

#[test]
fn the_hand_leaves_out_the_cards_still_flying_to_it() {
    let state = after_setup(7);
    let viewport = UiRect {
        min: UiPoint::ZERO,
        max: UiPoint::new(1920.0, 1080.0),
    };
    let held = state.player(state.active_player()).hand;
    let resource = Resource::ALL
        .into_iter()
        .find(|&resource| held.get(resource) > 0)
        .expect("setup paid out some cards");
    let mut arriving = ResourceCounts::default();
    arriving.add(resource, 1);
    let turn = TurnView {
        arriving,
        ..idle(None)
    };
    let all = hand_layout(&state, LocalSeat::HotSeat, viewport, None);
    let drawn = landed_hand(&state, viewport, turn);
    assert_eq!(drawn.cards.len(), all.cards.len() - 1);
    let last_copy = held.get(resource) - 1;
    assert!(drawn
        .cards
        .iter()
        .all(|card| !(card.id.face == hand::CardFace::Resource(resource)
            && card.id.copy == last_copy)));
}

#[test]
fn an_own_screen_shows_its_players_hand_on_every_turn() {
    let state = after_setup(7);
    let viewport = UiRect {
        min: UiPoint::ZERO,
        max: UiPoint::new(1920.0, 1080.0),
    };
    for index in 0..state.players().len() {
        let player = crate::rules::PlayerId::from_index(index);
        let seat = LocalSeat::Fixed(player);
        let hand = hand_layout(&state, seat, viewport, None);
        assert_eq!(
            hand.cards.len() as u32,
            state.player(player).hand.total(),
            "seat {index}"
        );
        assert_eq!(seat.waits(&state), player != state.active_player());
    }
    assert!(!LocalSeat::HotSeat.waits(&state));
}

#[test]
fn every_prompt_fits_its_box_on_one_line() {
    let fits = |prompt: &str| {
        let width = estimated_width(prompt, LABEL.size) + 2.0 * PROMPT_PADDING;
        assert!(width <= PROMPT_MAX_WIDTH, "{prompt:?} is {width} wide");
    };
    play_until(after_setup(7), |state| {
        fits(&status(state, idle(None)));
        fits(&status(state, idle(Some(Placement::Settlement))));
        fits(&waiting::note(state, false));
        fits(&waiting::note(state, true));
        false
    });
}
