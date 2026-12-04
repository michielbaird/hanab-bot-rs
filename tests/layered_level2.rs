//! A double finesse that a stale layered finesse hid, in a real game: game 2088081 of hanab.live (`HGroup2`, 3 players,
//! No Variant; seats: michiel-bot-1, gabrieldm12 (a human), michiel-bot-2).
//!
//! Turn 1: bot-1 clues green to gabrieldm12's g2, which no one can connect to a g1. Turn 3: bot-2 plays its slot 1 (order 14),
//! which is a y1, and read the clue as a layered finesse (the y1 in front of the g1), so it took its slot 2 (order 13) for the
//! g1, which is not a convention of level 2. Turn 5: gabrieldm12 clues 3 to bot-1's p3: bot-2's p1 (order 15, slot 1) and
//! p2 (order 13, slot 2) are a double finesse. With order 13 taken for the g1, bot-2 put the p2 on order 12, and at turn 6
//! played order 13 before the p1: a p2, a bomb.

use hanab_bot::basics::{Game, PerformAction};
use hanab_bot::logger::{self, LogLevel};
use hanab_bot::settings::ConventionKind;
use hanab_bot::tools::game_data::{GameData, build_game, load_variant};
use std::collections::HashMap;

const EXPORT: &str = include_str!("fixtures/layered_2088081.json");

/// The game as the player in `seat` sees it, before the action number `turn` (0-based).
fn game_before(turn: usize, seat: usize) -> Game {
    logger::set_level(LogLevel::Off);
    let mut data = GameData::parse(&serde_json::from_str(EXPORT).unwrap()).expect("the export");
    data.actions.truncate(turn);
    let variant = load_variant("No Variant", &HashMap::new()).unwrap();
    build_game(ConventionKind::HGroup(2), &data, variant, seat, true).expect("a game")
}

const BOT_2: usize = 2;

/// Bot-2 plays slot 1 (order 15, the p1) first at turn 6: the double finesse is played from the left.
#[test]
fn bot_2_plays_the_first_card_of_the_double_finesse() {
    let action = game_before(5, BOT_2).take_action();
    assert!(
        matches!(action, PerformAction::Play { target: 15 }),
        "{action:?}"
    );
}
