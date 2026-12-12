//! A finesse for a card that a bomb took, in a real game: game 2096885 of hanab.live (`HGroup5`, 3 players, No Variant; seats:
//! jabot4 (a bot of another kind), michiel-bot-1, sauvagesara (a human)).
//!
//! Turn 6: sauvagesara clues 2 to jabot4, touching a new r2 (order 16, slot 1) and the y2 that bot-1's 5 clue had chop moved.
//! Bot-1 reads the r2 as the focus, which needs an r1 from its own slot 1 (order 9, a finesse). Turn 7: jabot4 plays the r2 and
//! bombs, since the r1 has not been played. The r2 is gone, but bot-1 went on to play its slot 1 for the finesse at turn 8, and
//! bombed an r4.

use hanab_bot::basics::{Game, PerformAction};
use hanab_bot::logger::{self, LogLevel};
use hanab_bot::settings::ConventionKind;
use hanab_bot::tools::game_data::{GameData, build_game, load_variant};
use std::collections::HashMap;

const EXPORT: &str = include_str!("fixtures/lost_focus_2096885.json");

/// The game as the player in `seat` sees it, before the action number `turn` (0-based).
fn game_before(turn: usize, seat: usize) -> Game {
    logger::set_level(LogLevel::Off);
    let mut data = GameData::parse(&serde_json::from_str(EXPORT).unwrap()).expect("the export");
    data.actions.truncate(turn);
    let variant = load_variant("No Variant", &HashMap::new()).unwrap();
    build_game(ConventionKind::HGroup(5), &data, variant, seat, true).expect("a game")
}

const BOT_1: usize = 1;

/// The r2 that the finesse was for is gone, so bot-1 does not play slot 1 (order 9) as the r1.
#[test]
fn bot_1_does_not_finesse_for_a_card_that_bombed() {
    let action = game_before(7, BOT_1).take_action();
    assert!(
        !matches!(action, PerformAction::Play { target: 9 }),
        "{action:?}"
    );
}
