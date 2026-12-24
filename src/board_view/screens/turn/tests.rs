use calyx_engine::ui::UiContext;

use super::super::line;
use super::*;
use crate::board_view::test_games::{after_setup, after_setup_with_long_names, play_until};

/// How wide `text` is as a label, in HUD units.
fn label_width(text: &str) -> f32 {
    let size = UiContext::default().measure_text(LABEL.font, LABEL.size, text);
    size.width
}

#[test]
fn dice_show_only_once_the_active_player_rolled() {
    let state = after_setup(7);
    assert_eq!(rolled_this_turn(&state), None);
    let rolled = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    assert_eq!(rolled_this_turn(&rolled), rolled.last_roll());
    assert!(status(&rolled, idle(&HandMotion::default(), None)).starts_with("Rolled "));
}

#[test]
fn status_names_the_next_step() {
    let state = after_setup(7);
    assert_eq!(
        status(&state, idle(&HandMotion::default(), None)),
        "Roll the dice"
    );
    let main = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    assert!(
        status(&main, idle(&HandMotion::default(), Some(Placement::City)))
            .ends_with(", place the city")
    );
}

#[test]
fn the_robber_move_asks_for_a_tile() {
    let moving = play_until(after_setup(7), |state| {
        state.phase() == Phase::Robber(RobberStep::Move)
    })
    .expect("a 7 within 500 turns");
    assert_eq!(
        status(&moving, idle(&HandMotion::default(), None)),
        "Move the robber"
    );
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
        roll_chart::icon_rect(viewport, &state),
        action_column::item_rect(viewport, ColumnItem::Trade),
        phase_rect(viewport),
        sort_rect(viewport),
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
    let short = prompt_rect(viewport, label_width("Rolled 8"));
    assert_eq!(short.width(), phase.width());
    let long = prompt_rect(viewport, label_width("Rolled 7, Players 2, 3, 4 discard"));
    assert!(long.width() > short.width() && long.width() < PROMPT_MAX_WIDTH);
    let longest = prompt_rect(viewport, label_width(&"a".repeat(200)));
    assert_eq!(longest.width(), PROMPT_MAX_WIDTH);
    for rect in [short, long, longest] {
        assert_eq!(rect.max.x, phase.max.x);
        assert!(rect.max.y < phase.min.y);
    }
}

/// The view with no dice tumbling and `build` picked.
fn idle(hand: &HandMotion, build: Option<Placement>) -> TurnView<'_> {
    TurnView {
        seat: LocalSeat::HotSeat,
        build,
        tumbling: false,
        spot: None,
        chart: false,
        chat: Box::leak(Box::default()),
        hand,
    }
}

#[test]
fn the_discard_prompt_counts_the_cards_and_knows_one_from_many() {
    let owing = |owed| OwedDiscard {
        owed,
        picked: 0,
        confirm: None,
    };
    assert_eq!(owing(1).prompt(), "You must discard 1 card");
    assert_eq!(owing(5).prompt(), "You must discard 5 cards");
}

#[test]
fn the_roll_waits_while_the_dice_tumble() {
    let hand = HandMotion::default();
    let state = after_setup(7);
    let tumbling = TurnView {
        tumbling: true,
        ..idle(&hand, None)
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
fn every_prompt_shows_whole_in_its_box() {
    let ui = UiContext::default();
    let room = UiSize::new(PROMPT_MAX_WIDTH - 2.0 * PROMPT_PADDING, PROMPT_HEIGHT);
    let fits = |prompt: &str| {
        let fitted = line::fit(&ui, LABEL.font, LABEL.size, prompt, room);
        for line in &fitted.lines {
            let width = ui.measure_text(LABEL.font, fitted.size, line).width;
            assert!(width <= room.width, "{line:?} is {width} wide");
        }
    };
    let prompts_fit = |state: &GameState| {
        fits(&status(state, idle(&HandMotion::default(), None)));
        fits(&status(
            state,
            idle(&HandMotion::default(), Some(Placement::Settlement)),
        ));
        fits(&waiting::note(state, false));
        fits(&waiting::note(state, true));
        false
    };
    play_until(after_setup(7), prompts_fit);
    play_until(after_setup_with_long_names(7), prompts_fit);
}
