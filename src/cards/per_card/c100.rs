// C100 使用人頭 (Butler) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, ScoreBonusRule};

/// Returns the CardDefinition for C100 使用人頭 (Butler).
///
/// Occupation, no cost, no prerequisites, and 0 printed points. At final
/// scoring the owner gains 4 bonus points only when this card was played in
/// round 11 or earlier and physical house rooms strictly exceed family
/// members. The historical play round is recorded in the shared
/// `Player::played_card_rounds` ledger; rounds 12-14 remain legal plays but
/// score no bonus. Spec: data/bga-card-specs/C100.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C100".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::RoomsExceedPeoplePlayedByRound11,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, end_game_bonus, play, CardEffect, CardKind,
        CardSet, PostPlayDestination, ScoreBonusRule,
    };
    use crate::model::{Player, Tile};
    use crate::score::ScoringInput;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C100.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C100.json"
    ));

    fn set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Play C100 through the canonical boardless API, then set the final
    /// physical-room and family state used by the scoring contract.
    fn played_player(play_round: u8, rooms: usize, people: u8) -> Player {
        let set = set();
        let mut player = Player::new(0, 0);
        let mut hand = vec!["C100".to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            "C100",
            CardKind::Occupation,
            play_round,
            0,
        )
        .expect("C100 has no cost or play prerequisite");
        assert!(hand.is_empty());
        assert_eq!(
            player.played_card_rounds.get("C100").copied(),
            Some(play_round)
        );

        player.family = people;
        for (index, cell) in player.farm.iter_mut().enumerate() {
            cell.tile = if index < rooms { Tile::Room } else { Tile::Empty };
        }
        player
    }

    fn bonus(player: &Player) -> i32 {
        end_game_bonus(&set(), ScoringInput::new(player, 0))
    }

    #[test]
    fn c100_definition_matches_the_printed_card_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "C100");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::RoomsExceedPeoplePlayedByRound11,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C100 spec JSON");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let end_scoring = spec["effects"]
            .as_array()
            .expect("C100 effects")
            .iter()
            .find(|effect| effect["trigger"] == "end_scoring")
            .expect("C100 end-scoring effect");
        assert_eq!(end_scoring["conditions"][0]["predicate"], "card_play_round_lte");
        assert_eq!(end_scoring["conditions"][0]["params"]["round"], 11);
        assert_eq!(end_scoring["conditions"][1]["predicate"], "rooms_exceed_people");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C100 test contract JSON");
        let contract_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("C100 cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract_ids, spec_ids);
    }

    #[test]
    fn c100_scores_only_for_an_early_play_and_strictly_surplus_rooms() {
        // The four cases are the executable contract in data/bga-card-tests/C100.json.
        for (play_round, rooms, people, expected) in [
            (11, 3, 2, 4), // early play and rooms exceed people
            (12, 4, 2, 0), // late play forfeits the bonus
            (5, 2, 3, 0),  // fewer rooms than people
            (5, 2, 2, 0),  // equality is not strictly greater
        ] {
            let player = played_player(play_round, rooms, people);
            assert_eq!(
                bonus(&player),
                expected,
                "play round {play_round}, rooms {rooms}, people {people}"
            );
        }
    }

    #[test]
    fn c100_is_collected_once_and_available_to_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "C100")
                .count(),
            1
        );
        for players in 2..=4 {
            assert_eq!(
                card_set_for_game(players, true).definition("C100"),
                Some(&card_definition())
            );
        }
    }
}
