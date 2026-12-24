// D021 男児希望 (Recruitment) - per-card definition (Issue #3063, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D021 男児希望 (Recruitment).
///
/// Authority for this task is the base ledger row (`data/bga-card-base-ledger.csv`
/// D021): `cost` = 「1 飯」, `prerequisite` = 「家に人物がいない」, `card_text` =
/// 「家に空き部屋があるなら、「小さい進歩」アクションを得るたび、代わりに
/// 「家族を増やす」アクションを行える。」 (the same rows the spec JSON
/// `data/bga-card-specs/D021.json` carries: minor improvement, `food` 1,
/// 0 printed points, `played_area`).
///
/// Two parts of the printed card are modelled:
/// - The prerequisite 「家に人物がいない」 is a room without a person, i.e. the
///   owner's built rooms strictly exceed the family size at play time
///   (`CardRequirement::HasEmptyRoom`). The English card prints the same clause
///   as "provided you have room in your house".
/// - The permanent permission is
///   `PassiveRule::MinorActionFamilyGrowthSubstitute`: while an empty room
///   exists, the Meeting Place (the board's Minor Improvement action) also
///   accepts `Detail::FamilyGrowthInsteadOfMinor`, which takes a Family Growth
///   action in place of the improvement and keeps the start-player token the
///   placement grants. Like `AllowMajorViaMinor` (D026/E024) the permission is
///   derived live from the owner's played card definitions, so a card that is
///   only in hand never enables it and no `Player` field is added (saves and
///   replays re-derive it from the played area). The empty-room half is the
///   family-growth gate's own housing test, so a full house is rejected before
///   any state changes (spec case `D021-not-triggered`).
///
/// Scope note (AGENTS.md #3, "do not claim unverified coverage"): the
/// permission is wired for the board's Meeting Place placement only. Minor
/// Improvement actions GRANTED by other cards (the A095-style pending-action
/// path) and the AI detail policy keep their current behaviour until a
/// follow-up covers them; this card therefore does not claim those channels.
///
/// Registration: build.rs auto-collects this file into
/// `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so
/// D021 reaches the default registry for 2-4 players (the spec lists the card
/// as eligible at all three counts).
///
/// Spec: data/bga-card-specs/D021.json, test contract:
/// data/bga-card-tests/D021.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D021".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            // Ledger prerequisite 「家に人物がいない」: a room holds no person.
            CardEffect::Prerequisite {
                rule: CardRequirement::HasEmptyRoom,
            },
            // 「小さい進歩」アクションを得るたび、代わりに「家族を増やす」.
            CardEffect::Passive {
                rule: PassiveRule::MinorActionFamilyGrowthSubstitute,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, minor_action_family_growth_substitute,
        minor_action_family_growth_substitute_for_defs, play, verified_band_a_cards,
        verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space, Tile};

    const CARD: &str = "D021";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D021.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D021.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d021_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D021");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        // Ledger cost column 「1 飯」.
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // Ledger prerequisite column 「家に人物がいない」.
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasEmptyRoom,
                },
                // Ledger card_text: 小さい進歩アクションを家族を増やすに置換.
                CardEffect::Passive {
                    rule: PassiveRule::MinorActionFamilyGrowthSubstitute,
                },
            ]
        );
    }

    #[test]
    fn d021_spec_and_contract_describe_the_substitution() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D021 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "男児希望");
        assert_eq!(spec["identity"]["name_en"], "Recruitment");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement_declined");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        // 「家に空き部屋があるなら」: the empty-room condition of the printed text.
        assert_eq!(effect["conditions"][1]["predicate"], "has_empty_room");
        assert_eq!(effect["steps"][0]["operation"], "grant_action");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "action": "family_growth" })
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D021 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(contract, vec!["D021-normal", "D021-not-triggered"]);

        // D021-normal: one empty room, the Minor Improvement is declined in
        // favour of the growth.
        let normal = &tests["cases"][0];
        assert_eq!(normal["setup"]["empty_rooms"], 1);
        assert_eq!(normal["action"]["decline_improvement"], "minor");
        assert_eq!(normal["expected"]["family_growth_granted"], true);
        // D021-not-triggered: no empty room, no growth.
        let not_triggered = &tests["cases"][1];
        assert_eq!(not_triggered["setup"]["empty_rooms"], 0);
        assert_eq!(not_triggered["action"]["decline_improvement"], "minor");
        assert_eq!(not_triggered["expected"]["family_growth_granted"], false);
    }

    #[test]
    fn d021_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D021 exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A chain must register D021 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D021 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- play prerequisite (ledger: 家に人物がいない) ----------------

    fn play_d021(player: &mut Player) -> (Result<(), String>, Vec<String>) {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec![CARD.to_string()];
        let result = play(
            &set,
            &mut hand,
            player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        );
        (result, hand)
    }

    /// `Player::new` starts with the two starting rooms (cells 0 and 5) and a
    /// family of two, so one extra room makes exactly one empty room.
    fn player_with_rooms(rooms: usize) -> Player {
        let mut player = Player::new(0, 0);
        if rooms >= 3 {
            player.farm[1].tile = Tile::Room;
        }
        assert_eq!(player.rooms(), rooms);
        player.supply.set(Good::Food, 1);
        player
    }

    #[test]
    fn d021_plays_only_with_an_empty_room() {
        // 3 rooms / 2 family -> one empty room: the printed prerequisite holds.
        let mut player = player_with_rooms(3);
        let (result, hand) = play_d021(&mut player);
        result.expect("an empty room allows the play");
        assert!(hand.is_empty());
        assert_eq!(
            player.supply.get(Good::Food),
            0,
            "the printed 1 food is paid"
        );
        assert!(player.played_cards.contains(&CARD.to_string()));

        // 2 rooms / 2 family -> no empty room: the prerequisite fails and
        // nothing is paid (the validator runs before payment).
        let mut player = player_with_rooms(2);
        let before = player.clone();
        let (result, hand) = play_d021(&mut player);
        assert!(result.is_err(), "no empty room must block the play");
        assert_eq!(player, before, "a rejected play changes nothing");
        assert_eq!(hand, vec![CARD.to_string()], "the card stays in hand");
    }

    #[test]
    fn d021_plays_without_supplies_other_than_the_food_cost() {
        // The ledger cost is food only; wood/clay/reed/stone are untouched.
        let mut player = player_with_rooms(3);
        let (result, _) = play_d021(&mut player);
        result.expect("only the printed food cost is required");
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Reed), 0);
        assert_eq!(player.supply.get(Good::Stone), 0);
    }

    // ---------------- permission helper ----------------

    #[test]
    fn d021_permission_requires_the_card_in_the_played_area() {
        let definitions = vec![card_definition()];
        assert!(
            !minor_action_family_growth_substitute_for_defs(&definitions, &[]),
            "no played card, no permission"
        );
        assert!(
            !minor_action_family_growth_substitute_for_defs(&definitions, &["A004".to_owned()]),
            "another card never grants the permission"
        );
        assert!(minor_action_family_growth_substitute_for_defs(
            &definitions,
            &[CARD.to_owned()]
        ));
    }

    // ---------------- contract behaviour (real engine flow) ----------------

    /// Two-player game where seat 0 may own the played D021 and may have an
    /// empty room. The starting farm has 2 rooms and 2 family members, so
    /// `extra_room` adds a third room (one empty room). D021 is removed from
    /// the dealt hands/undealt pile before the fixture pins ownership, so the
    /// seed's deal keeps its untouched composition (the D010 fixture pattern).
    fn game_with_d021(played: bool, extra_room: bool) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 21,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if played {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        if extra_room {
            game.public.players[0].farm[1].tile = Tile::Room;
        }
        game.public.players[0].supply.set(Good::Food, 2);
        game.public.active_player = 0;
        game
    }

    fn meeting_place_growth() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::FamilyGrowthInsteadOfMinor,
        }
    }

    /// D021-normal: with a played D021 and one empty room, the Meeting Place
    /// placement grows the family instead of taking an improvement, keeps the
    /// owner's food (the substitution itself is free), takes the start-player
    /// token and leaves the card in the played area.
    #[test]
    fn d021_meeting_place_growth_replaces_the_improvement() {
        let mut game = game_with_d021(true, true);
        assert_eq!(game.public.players[0].rooms(), 3);
        assert_eq!(game.public.players[0].family, 2);
        let food_before = game.public.players[0].supply.get(Good::Food);

        game.apply(meeting_place_growth())
            .expect("an empty room and a played D021 allow the substitution");

        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3, "the family grows by one");
        assert_eq!(owner.newborns, 1, "the new member is a newborn");
        assert_eq!(
            owner.supply.get(Good::Food),
            food_before,
            "the printed substitution costs no food"
        );
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "the card stays in the played area"
        );
        assert_eq!(game.public.players[1].family, 2, "the opponent never grows");
        assert_eq!(
            game.public.start_player, 0,
            "the Meeting Place still grants the start-player token"
        );
        assert!(
            game.public.used.contains(&Space::MeetingPlace),
            "the space is consumed by the placement"
        );
        assert!(
            game.pending.is_none(),
            "the substitution raises no decision"
        );
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
    }

    /// Without the played card the detail is rejected and nothing changes (the
    /// permission is derived from the played area only).
    #[test]
    fn d021_meeting_place_growth_requires_the_played_card() {
        let mut game = game_with_d021(false, true);
        let before = game.search_clone();
        let result = game.apply(meeting_place_growth());
        assert!(
            result.is_err(),
            "the substitution needs the card in the played area"
        );
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.active_player, before.public.active_player);
        assert!(
            !game.public.used.contains(&Space::MeetingPlace),
            "a rejected detail does not consume the space"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            before.public.players[0].supply.get(Good::Food)
        );
    }

    /// D021-not-triggered: with as many rooms as family members the printed
    /// 「家に空き部屋があるなら」 clause fails, so the growth is rejected and
    /// no state changes.
    #[test]
    fn d021_meeting_place_growth_requires_an_empty_room() {
        let mut game = game_with_d021(true, false);
        assert_eq!(game.public.players[0].rooms(), 2);
        assert_eq!(game.public.players[0].family, 2);
        let result = game.apply(meeting_place_growth());
        assert!(result.is_err(), "a full house must reject the growth");
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].newborns, 0);
        assert!(!game.public.used.contains(&Space::MeetingPlace));
        assert_eq!(game.public.active_player, 0, "seat 0 may act again");
    }

    /// The permission is optional: with the card played and an empty room the
    /// ordinary Meeting Place choices stay legal (`Detail::None` declines).
    #[test]
    fn d021_ordinary_meeting_place_choices_stay_legal() {
        let mut game = game_with_d021(true, true);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .expect("declining the improvement is still legal");
        assert_eq!(game.public.players[0].family, 2, "no growth was taken");
        assert_eq!(game.public.start_player, 0);
        assert_eq!(game.public.active_player, 1);
    }

    /// The definition carries no other card either: the effect list is exactly
    /// the prerequisite plus the permission (no stray on-play gain).
    #[test]
    fn d021_effect_list_is_the_prerequisite_and_the_permission() {
        let definition: CardDefinition = card_definition();
        assert_eq!(definition.effects.len(), 2);
        assert!(matches!(
            definition.effects[0],
            CardEffect::Prerequisite {
                rule: CardRequirement::HasEmptyRoom
            }
        ));
        assert!(matches!(
            definition.effects[1],
            CardEffect::Passive {
                rule: PassiveRule::MinorActionFamilyGrowthSubstitute
            }
        ));
        // The convenience wrapper agrees with the definitions-only helper.
        let set = CardSet {
            definitions: vec![definition],
        };
        assert!(minor_action_family_growth_substitute(
            &set,
            &[CARD.to_owned()]
        ));
        assert!(!minor_action_family_growth_substitute(&set, &[]));
    }

    /// Engine ordering (2016 Lookout: family growth first, then the minor
    /// improvement): at the family-growth spaces the engine grows the family
    /// and only then validates and plays the follow-up minor, so the
    /// `HasEmptyRoom` prerequisite is judged against the POST-growth state.
    /// With exactly one empty room the growth fills the last room and the
    /// follow-up play is rejected with no state change, while the plain
    /// growth stays legal. The card-aware policy mirrors this with its
    /// post-growth playability projection (`family_growth_follow_up_minor_
    /// is_judged_after_the_growth` in policy tests); pinning the engine side
    /// here keeps that pairing explicit.
    #[test]
    fn d021_growth_follow_up_is_judged_after_the_growth() {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 21,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        game.public
            .revealed
            .push(crate::model::RoundCard::FamilyGrowthWithRoom);
        game.public.round = 1;
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.cards.hands[0].push(CARD.to_owned());
        // 3 rooms / 2 family: one empty room is exactly what the growth
        // consumes, so D021's empty-room prerequisite no longer holds when
        // the follow-up play is validated.
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.active_player = 0;

        let before = game.public.players[0].clone();
        let result = game.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::GrowWithMinor {
                card_id: CARD.to_owned(),
            },
        });
        assert!(
            matches!(&result, Err(err) if err.contains("prerequisites")),
            "the growth fills the last room, so the follow-up D021 play must be rejected: {result:?}"
        );
        assert_eq!(
            game.public.players[0].family, before.family,
            "no growth committed"
        );
        assert_eq!(game.public.players[0].rooms(), before.rooms());
        assert!(
            game.cards.hands[0].contains(&CARD.to_owned()),
            "the rejected card stays in hand"
        );
        assert!(!game.public.used.contains(&Space::FamilyGrowthWithRoom));

        // The plain growth at the same state is still legal.
        game.apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .expect("the plain growth does not involve the prerequisite");
        assert_eq!(game.public.players[0].family, before.family + 1);
    }
}
