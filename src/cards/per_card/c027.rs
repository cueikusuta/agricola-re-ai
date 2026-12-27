// C027 建築設計図 (Blueprint) - per-card definition (Issue #3714).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, MajorViaMinorScope, PassiveRule, PostPlayDestination,
};
use crate::model::{Good, Improvement};

/// The three craft majors C027 names: 家具製作所 (Joinery), 製陶所 (Pottery) and
/// カゴ製作所 (Basketmaker's Workshop, `Improvement::Basketry`).
///
/// The BGA spec (`data/bga-card-specs/C027.json`) spells them
/// `joinery` / `pottery` / `basketmakers_workshop`; the engine enum names the
/// third `Basketry`, which is the same printed カゴ製作所 (printed cost
/// 2 reed + 2 stone, `Improvement::cost`). `docs/vocab-design/improvement-action-remapping.md`
/// §2.1 records the same mapping.
fn craft_workshops() -> Vec<Improvement> {
    vec![
        Improvement::Joinery,
        Improvement::Pottery,
        Improvement::Basketry,
    ]
}

/// Returns the CardDefinition for C027 建築設計図 (Blueprint).
///
/// Minor improvement, cost 1 food, 0 printed points, no prerequisite (ledger
/// row C027; printed body: 「あなたは大きい進歩の「家具製作所」、「製陶所」、
/// 「カゴ製作所」を「小さい進歩」アクションで獲得できる。それらの建設コストは
/// 石材1少なくなる。」 / "You can build the major improvements Joinery,
/// Pottery, and Basketmaker's Workshop even when taking a Minor Improvement
/// action. They each cost you 1 stone less.").
///
/// Two effects, both expressed with the existing improvement-action-remapping
/// vocabulary so the engine derives them live from the played area and no
/// `Player` field is added:
///
/// 1. `PassiveRule::AllowMajorViaMinorScoped` with
///    `MajorViaMinorScope::Only([Joinery, Pottery, Basketry])` lets the owner
///    build exactly those three majors on a 「小さい進歩」アクション
///    (`Space::MeetingPlace`, read through `major_via_minor_allowed`), on top
///    of the ordinary Major Improvement space. The card has to be in the played
///    area, never merely in hand.
/// 2. `PassiveRule::ScopedMajorDiscount` with the same scope and
///    `[(Stone, 1)]` takes 1 stone off each of the three, through
///    `scoped_major_discounts_for_defs` / `major_cost_with_cards`.
///
/// Rulings and sources (the ledger `card_text` is the primary record this task
/// implements):
///
/// - The printed discount is unconditional: 「それらの建設コストは石材1少なく
///   なる」 / "They each cost you 1 stone less" names the three improvements,
///   not the action that buys them. The card is therefore implemented with the
///   scope over those three majors — interpretation (a) of open point U4 in
///   `docs/vocab-design/improvement-action-remapping.md` §7 ("buying one of the
///   three" rather than "only on the minor-improvement path"), which is also
///   the shape `data/bga-card-specs/C027.json` records as the unconditional
///   `when_buying` effect. No official FAQ covering this point was found; the
///   Japanese transcription quoted above comes from the third-party BGA wiki
///   card page https://agricola.cloudfree.jp/?p=3062 (Japanese, page last
///   updated 2024-10-10, unofficial) and matches the ledger text word for word.
/// - Unofficial corroboration for the two smaller points. One craft major per
///   action ("No, you can not build them all in one action. One per action.",
///   BoardGameGeek thread 2067855, 2018-09-30, unofficial) is already the
///   engine's one-detail-per-placement rule, and a craft major bought this way
///   stays a major improvement (BGG thread 2271122, 2019-09-06, unofficial),
///   which follows from buying it off the major-improvement market.
///
/// The ledger (`data/bga-card-base-ledger.csv`) and the spec JSON keep
/// `implementation_status: not_started` because both records are read-only for
/// this task (the A029/A072 precedent); the source evidence is the `c027_*`
/// tests below.
///
/// Spec: data/bga-card-specs/C027.json, test contract:
/// data/bga-card-tests/C027.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C027".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::Passive {
                rule: PassiveRule::AllowMajorViaMinorScoped {
                    scope: MajorViaMinorScope::Only(craft_workshops()),
                    cost_override: None,
                    cost_mode: None,
                },
            },
            CardEffect::Passive {
                rule: PassiveRule::ScopedMajorDiscount {
                    scope: MajorViaMinorScope::Only(craft_workshops()),
                    discounts: vec![(Good::Stone, 1)],
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, craft_workshops};
    use crate::cards::{
        card_set_for_game, major_via_minor_allowed, scoped_major_discounts_for_defs, CardEffect,
        CardKind, MajorViaMinorScope, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Good, Improvement, Space};

    const CARD: &str = "C027";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C027.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C027.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c027_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "C027");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let workshops = craft_workshops();
        assert_eq!(workshops.len(), 3);
        assert!(workshops.contains(&Improvement::Joinery));
        assert!(workshops.contains(&Improvement::Pottery));
        assert!(workshops.contains(&Improvement::Basketry));

        match definition.effects.as_slice() {
            [CardEffect::Passive { rule: allow }, CardEffect::Passive { rule: discount }] => {
                assert!(matches!(
                    allow,
                    PassiveRule::AllowMajorViaMinorScoped {
                        scope: MajorViaMinorScope::Only(list),
                        cost_override: None,
                        cost_mode: None,
                    } if list == &workshops
                ));
                assert!(matches!(
                    discount,
                    PassiveRule::ScopedMajorDiscount {
                        scope: MajorViaMinorScope::Only(list),
                        discounts,
                    } if list == &workshops && discounts == &vec![(Good::Stone, 1)]
                ));
            }
            other => panic!("unexpected C027 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C027 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "建築設計図");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{ "good": "food", "amount": 1 }]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C027 contract");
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
    }

    #[test]
    fn c027_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("C027 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- effect 1: the three craft majors via a minor action ----------------

    #[test]
    fn c027_lets_the_owner_build_only_the_three_craft_workshops_via_a_minor_action() {
        let set = card_set_for_game(2, true);
        let played = vec![CARD.to_owned()];
        for major in craft_workshops() {
            assert!(
                major_via_minor_allowed(&set, &played, major),
                "{major:?} must be buildable with a Minor Improvement action once C027 is played"
            );
        }
        // Majors outside C027 stay off the Minor Improvement action.
        for other in [
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Fireplace2,
            Improvement::Hearth4,
            Improvement::LargePottery,
        ] {
            assert!(!major_via_minor_allowed(&set, &played, other));
        }
        // A card in hand only (nothing in the played area) grants nothing.
        assert!(!major_via_minor_allowed(&set, &[], Improvement::Joinery));
    }

    // ---------------- effect 2: 1 stone less on those three ----------------

    #[test]
    fn c027_stone_discount_covers_only_the_three_craft_workshops() {
        let set = card_set_for_game(2, true);
        let played = vec![CARD.to_owned()];
        for major in craft_workshops() {
            let discounts = scoped_major_discounts_for_defs(&set.definitions, &played, major);
            assert_eq!(discounts, vec![(Good::Stone, 1)]);
        }
        // The discount must not leak to any other major improvement.
        for other in [
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Fireplace2,
            Improvement::Hearth4,
            Improvement::LargePottery,
        ] {
            let discounts = scoped_major_discounts_for_defs(&set.definitions, &played, other);
            assert!(discounts.is_empty(), "no discount for {other:?}");
        }
        // The discount is read from the played area, never from the hand.
        let joinery = Improvement::Joinery;
        let hand_only = scoped_major_discounts_for_defs(&set.definitions, &[], joinery);
        assert!(hand_only.is_empty());
    }

    // ---------------- engine end to end ----------------

    /// Put `card_id` into player 0's hand, removing it from every other zone so
    /// the card-location partition stays consistent.
    fn ensure_in_hand(game: &mut Game, card_id: &str) {
        if game.cards.hands[0].iter().any(|c| c == card_id) {
            return;
        }
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != card_id);
        }
        game.cards.undealt.retain(|c| c != card_id);
        for player in &mut game.public.players {
            player.played_cards.retain(|c| c != card_id);
        }
        game.cards.hands[0].push(card_id.to_owned());
    }

    /// Round 1 fixture with the Meeting Place free, player 0 on turn and C027 in
    /// hand (the `tests/d026_e024_major_via_minor.rs` shape).
    fn meeting_place_fixture(wood: u32, stone: u32) -> Game {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3714,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        game.start_round().expect("round 1 must start");
        game.public.used.remove(&Space::MeetingPlace);
        game.public.players[0].supply.food = 5;
        game.public.players[0].supply.wood = wood;
        game.public.players[0].supply.stone = stone;
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] -= 1;
        ensure_in_hand(&mut game, CARD);
        game
    }

    /// Re-arm player 0 for one more placement on the Meeting Place.
    fn rearm_meeting_place(game: &mut Game) {
        game.public.active_player = 0;
        game.public.used.remove(&Space::MeetingPlace);
        game.public.workers_placed[0] = game.public.work_quota[0].saturating_sub(1);
    }

    #[test]
    fn c027_costs_one_food_and_buys_joinery_for_one_less_stone() {
        let mut game = meeting_place_fixture(2, 1);
        let food_before = game.public.players[0].supply.food;
        let play = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        };
        game.apply_with_harvest_policy(play, &SimpleHarvestDetails)
            .expect("C027 must be playable for 1 food");
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert!(game.public.players[0]
            .played_cards
            .contains(&CARD.to_owned()));

        // A second Minor Improvement action: Joinery prints 2 wood + 2 stone and
        // C027 takes 1 stone off, so 2 wood + 1 stone is exactly enough.
        rearm_meeting_place(&mut game);
        let market = &game.public.improvement_market;
        assert!(market.contains(&Improvement::Joinery));
        let wood_before = game.public.players[0].supply.wood;
        let buy = Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        };
        game.apply_with_harvest_policy(buy, &SimpleHarvestDetails)
            .expect("C027 buys Joinery on a Minor Improvement action");
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Joinery));
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.wood, wood_before - 2);
    }

    #[test]
    fn c027_joinery_is_rejected_on_a_minor_action_without_the_card_in_play() {
        let mut game = meeting_place_fixture(10, 10);
        let buy = Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        };
        let result = game.apply_with_harvest_policy(buy, &SimpleHarvestDetails);
        let err = result.expect_err("a Minor Improvement action rejects Joinery");
        assert!(err.contains("not allowed"), "unexpected error: {err}");
    }
}
