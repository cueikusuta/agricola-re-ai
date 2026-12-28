// E130 やり手 (Overachiever). Printed body (`data/bga-card-base-ledger.csv`
// row E130 `card_text`; the spec is `data/bga-card-specs/E130.json`):
// 「子供がほしい」のアクションスペースを使うたびに、追加で進歩1つを建設する
// か出すことができる。その進歩のコストは選んだ資材において1つ少なくなる。
//
// Engine mapping:
// - the timing is `BeforeWorkerSpace` on the two 「子供がほしい」 spaces
//   (`Space::FamilyGrowthWithRoom` / `Space::FamilyGrowthNoRoom`), because the
//   offer opens on placement, before the space's own family growth and before
//   Basic Wish for Children's minor improvement (BGA bug #188362 publisher
//   ruling; see `docs/rule-decisions.md`);
// - the offer itself is opened by `card_events::dispatch_before_work_step`
//   (the C112 before-work channel) as
//   `PendingKind::DiscountedImprovementAction`, whose candidates come from
//   `card_events::worker::discounted_improvement_options` and whose cost
//   arithmetic lives in `src/improvement_discount_ops.rs`;
// - the printed 「〜できる」 stays optional, and the headless default declines.

use crate::action_timing_ops::ActionTimingRule;
use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};

/// Returns the CardDefinition for E130 やり手 (Overachiever).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E130".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ActionTiming(ActionTimingRule::e130_overachiever()),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingPhase, ActionTimingRule,
        ActionTimingScenario,
    };
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::{Player, Space};

    const CARD: &str = "E130";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E130.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E130.json"
    ));

    /// The single timing rule carried by the definition.
    fn e130_rule() -> ActionTimingRule {
        match card_definition().effects.as_slice() {
            [CardEffect::Passive {
                rule: PassiveRule::ActionTiming(rule),
            }] => rule.clone(),
            other => panic!("E130 carries exactly one action-timing passive, got {other:?}"),
        }
    }

    fn e130_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e130_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // 「子供がほしい」のアクションスペースを使うたびに … コストは選んだ資材
        // において1つ少なくなる: both Wish for Children spaces, before the
        // space resolves, one material of the owner's choice, optional.
        assert_eq!(
            e130_rule(),
            ActionTimingRule {
                card_id: CARD.to_owned(),
                phase: ActionTimingPhase::BeforeWorkerSpace,
                condition: ActionSpaceCondition::SpaceIn(vec![
                    Space::FamilyGrowthWithRoom,
                    Space::FamilyGrowthNoRoom,
                ]),
                effect: ActionTimingEffect::GrantDiscountedImprovement { discount: 1 },
                optional: true,
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E130 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "やり手");
        assert_eq!(spec["identity"]["name_en"], "Overachiever");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "before_worker_space");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "worker_space_used"
        );
        assert_eq!(
            spec["effects"][0]["conditions"][0]["params"]["spaces"],
            serde_json::json!(["basic_wish_for_children", "urgent_wish_for_children"])
        );
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["kind"],
            "play_or_build_improvement"
        );
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["cost_reduction"], 1);
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["in_chosen_resource"].as_bool(),
            Some(true)
        );
        assert_eq!(spec["effects"][0]["optional"].as_bool(), Some(true));
        assert_eq!(spec["effects"][0]["frequency"], "every_use");
        assert_eq!(spec["effects"][0]["snapshot"], "before_event");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E130 contract JSON");
        let cases: Vec<&str> = contract["cases"]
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec![
                "E130-normal",
                "E130-urgent-wish",
                "E130-timing-before-grow",
            ]
        );
    }

    // Issue #3593 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn e130_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn e130_is_dealt() {
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(CARD).is_some());
        }
    }

    // ---------------- timing applier ----------------

    /// The shared timing applier cannot open the offer (it has no hand and no
    /// improvement market), so it must refuse instead of silently resolving
    /// something else. The before-work dispatcher owns the offer.
    #[test]
    fn e130_offer_is_not_resolved_by_the_shared_timing_applier() {
        for space in [Space::FamilyGrowthWithRoom, Space::FamilyGrowthNoRoom] {
            let mut scenario =
                ActionTimingScenario::new(2, 3593).with_timing_rule(0, e130_rule());
            let outcome = scenario.trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                space,
                true,
                None,
            );
            assert!(
                outcome.is_err(),
                "{space:?} must be refused by the shared applier"
            );
            assert_eq!(scenario.player(0).supply.clay, 0, "nothing was granted");
        }
    }

    // ---------------- play legality ----------------

    /// The printed card has no cost and no prerequisite: it plays for free into
    /// the played area at any round.
    #[test]
    fn e130_plays_for_free_into_the_played_area() {
        let set = e130_set();
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("a costless occupation plays with an empty supply");
        assert!(hand.is_empty(), "the card leaves the hand");
        assert_eq!(player.played_cards, vec![CARD]);
    }
}

#[cfg(test)]
mod live_tests {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    use crate::cards::{card_definition, CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::engine::action_grant_tests::draft;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space, Supply, Tile};
    use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

    /// E130 played at Lessons, `round_card` revealed, four rooms for the
    /// 2-person household and two clay.
    ///
    /// Returns the pristine state (E130 still in hand, no recorded events) and
    /// the state after the occupation play. `roundtrip` replays the log from
    /// its origin, so the first value has to be the state *before* the Lessons
    /// event rather than a clone taken after it.
    fn e130_played_setup(round_card: RoundCard) -> (crate::model::Game, crate::model::Game) {
        let mut game = draft("E130", 2);
        // The 2-person house starts with rooms at farm cells 0 and 5; adding
        // cells 1 and 2 gives four rooms, so the Wish for Children room check
        // passes for a 2-person household.
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        game.public.players[0].supply.clay = 2;
        // Revealing a card must keep Game::validate's invariants
        // (revealed.len() == round and an exact revealed/hidden partition
        // of the 14 round cards), or roundtrip replay rejects the setup
        // with "round/revealed count mismatch" (d150/a072 fixture pattern).
        if !game.public.revealed.contains(&round_card) {
            game.public.revealed.push(round_card);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        let initial = game.clone();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E130".into(),
            },
        })
        .unwrap();
        assert!(game.public.players[0].played_cards.contains(&"E130".into()));
        // Lessons is a worker placement, so the turn rotates to seat 1.
        // Give seat 1 one real worker move so the following Wish for Children
        // placement runs on seat 0's own turn; the log then replays from the
        // pristine state above (roundtrip origin).
        crate::engine::action_grant_tests::take(&mut game, Space::Fishing);
        assert_eq!(game.public.active_player, 0);
        (initial, game)
    }

    /// E130 played and the Basic Wish for Children space revealed: the state
    /// every discount case below starts from.
    fn wish_for_children_setup() -> (crate::model::Game, crate::model::Game) {
        e130_played_setup(RoundCard::FamilyGrowthWithRoom)
    }

    /// Save/reload round-trip for a hand-rigged fixture (d150/B025 pattern):
    /// the setup edits (extra rooms, clay, revealed round card) are baked into
    /// the recorded events' prestate hashes, so `Game::load_json`'s organic
    /// replay from the deal-time initial state cannot reconstruct them
    /// (`replay prestate hash mismatch`). Assert the canonical save path
    /// (save_json then deserialize) preserves both hashes instead.
    fn assert_save_roundtrip(game: &crate::model::Game) {
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<crate::model::Game>(&saved)
            .expect("deserialize the save");
        assert_eq!(
            restored.state_hash(),
            game.state_hash(),
            "save/reload preserves state hash"
        );
        assert_eq!(
            restored.integrity_hash(),
            game.integrity_hash(),
            "save/reload preserves the integrity hash"
        );
    }

    /// Position of the offer for `improvement`, with its discounted cost.
    fn offer_for(
        kind: &PendingKind,
        improvement: Improvement,
    ) -> (usize, std::collections::BTreeMap<Good, u32>) {
        let PendingKind::DiscountedImprovementAction { options, .. } = kind else {
            panic!("expected the E130 discounted improvement offer, got {kind:?}");
        };
        options
            .iter()
            .enumerate()
            .find_map(|(position, option)| match option {
                MajorOrMinorOption::Major {
                    improvement_id,
                    cost,
                } if improvement_id == improvement.id() => Some((position, cost.clone())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{improvement:?} is not offered"))
    }

    /// Contract cases `E130-normal` and `E130-timing-before-grow`: placing the
    /// worker on Basic Wish for Children opens the offer BEFORE the space's own
    /// family growth, and the chosen major is bought at one clay less while the
    /// family still grows.
    #[test]
    fn e130_offers_one_clay_less_on_a_major_before_the_family_grows() {
        let (_initial, mut game) = wish_for_children_setup();
        let step = game
            .apply_with_decisions(Action {
                space: Space::FamilyGrowthWithRoom,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(pending) = step else {
            panic!("E130 must open the discounted improvement offer");
        };
        assert_eq!(pending.player, 0);
        let PendingKind::DiscountedImprovementAction {
            source_card,
            discount,
            declinable,
            trigger_space,
            ..
        } = &pending.kind
        else {
            panic!("expected the E130 discounted improvement offer");
        };
        assert_eq!(source_card, "E130");
        assert_eq!(*discount, 1);
        assert!(*declinable, "the printed 「〜できる」 stays optional");
        assert_eq!(*trigger_space, Space::FamilyGrowthWithRoom);
        // The offer opens on placement: the newborn is not there yet.
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.workers_placed[0], 1);

        let (position, cost) = offer_for(&pending.kind, Improvement::Fireplace2);
        assert_eq!(
            cost,
            std::collections::BTreeMap::from([(Good::Clay, 1)]),
            "2 clay - 1 in the chosen material"
        );

        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Fireplace2));
        assert_eq!(owner.supply.clay, 1, "the printed one-clay reduction");
        assert_eq!(owner.family, 3, "the space's own family growth still runs");
        assert_eq!(owner.newborns, 1);
        assert_eq!(game.public.workers_placed[0], 2);
        assert_save_roundtrip(&game);
    }

    /// Declining the printed 「〜できる」 leaves the supply untouched and still
    /// resolves the space itself.
    #[test]
    fn e130_decline_keeps_the_supply_and_still_grows_the_family() {
        let (_initial, mut game) = wish_for_children_setup();
        assert!(matches!(
            game.apply_with_decisions(Action {
                space: Space::FamilyGrowthWithRoom,
                detail: Detail::None,
            })
            .unwrap(),
            Transition::Paused(_)
        ));
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None,
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert!(owner.improvements.is_empty(), "nothing was built");
        assert_eq!(owner.supply.clay, 2, "nothing was paid");
        assert_eq!(owner.family, 3);
        assert_save_roundtrip(&game);
    }

    /// Contract case `E130-urgent-wish`: the Urgent Wish for Children space
    /// (no room needed) opens the same offer.
    #[test]
    fn e130_offers_the_discount_on_the_urgent_wish_space_too() {
        let (_initial, mut game) = e130_played_setup(RoundCard::FamilyGrowthNoRoom);
        let step = game
            .apply_with_decisions(Action {
                space: Space::FamilyGrowthNoRoom,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(pending) = step else {
            panic!("the urgent wish space must open the offer");
        };
        assert!(matches!(
            &pending.kind,
            PendingKind::DiscountedImprovementAction { .. }
        ));
        let (_position, cost) = offer_for(&pending.kind, Improvement::Fireplace2);
        assert_eq!(
            cost,
            std::collections::BTreeMap::from([(Good::Clay, 1)])
        );
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].family, 3);
        assert_save_roundtrip(&game);
    }

    /// No legal candidate even with the reduction means nothing to decide: the
    /// effect resolves inside the work action instead of pausing the game.
    #[test]
    fn e130_offers_nothing_when_no_improvement_is_affordable() {
        let (_initial, mut game) = wish_for_children_setup();
        // An empty hand, an empty market and an empty supply leave no candidate
        // at all, so the offer cannot open for a price the owner cannot pay.
        game.cards.hands[0].clear();
        game.public.improvement_market.clear();
        game.public.players[0].supply = Supply::default();
        let step = game
            .apply_with_decisions(Action {
                space: Space::FamilyGrowthWithRoom,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(step, Transition::Completed));
        assert_eq!(game.public.players[0].family, 3);
    }

    /// A second household (no E130) sees no offer at all.
    #[test]
    fn e130_offer_needs_the_card() {
        let (_initial, mut game) = wish_for_children_setup();
        game.public.players[0]
            .played_cards
            .retain(|card| card != "E130");
        let step = game
            .apply_with_decisions(Action {
                space: Space::FamilyGrowthWithRoom,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(step, Transition::Completed));
        assert_eq!(game.public.players[0].family, 3);
    }

    /// A filler card so a custom set satisfies `CardSet::validate`'s
    /// seven-cards-per-kind-per-player floor without inventing a second real
    /// card. Filler minors cost 1 wood: a player holding none never gets one
    /// offered, which keeps the E130 candidate list exactly what the test
    /// describes.
    fn filler(kind: CardKind, index: usize) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: format!("E130_FILLER_{}_{}", kind as u8, index),
            kind,
            cost: match kind {
                CardKind::Occupation => vec![],
                CardKind::MinorImprovement => vec![(Good::Wood, 1)],
                CardKind::MultiType => vec![],
            },
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Issue #4152: E064 bought through E130's discounted improvement action
    /// must still open its printed on-play bake. The action recorded for the
    /// discount is the Wish for Children placement, not a minor purchase, so
    /// the offer is identified by the replay cursor's played card with the
    /// trigger space carried as a label. The opened offer survives a
    /// save/reload and resolves exactly once.
    #[test]
    fn e130_discounted_e064_opens_the_on_play_bake_and_survives_save_load() {
        const OVEN: &str = "E064";

        let mut definitions = vec![
            super::card_definition(),
            card_definition(OVEN).expect("the real E064 definition"),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for index in 0..13 {
                definitions.push(filler(kind, index));
            }
        }
        let set = CardSet { definitions };
        set.validate(2)
            .expect("the E130 + E064 game set must be valid");

        let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
            range.map(|index| filler(CardKind::Occupation, index).id).collect()
        };
        let minors = |range: std::ops::Range<usize>| -> Vec<String> {
            range
                .map(|index| filler(CardKind::MinorImprovement, index).id)
                .collect()
        };
        let mut seat0 = vec![CARD.to_owned()];
        seat0.extend(occupations(0..6));
        seat0.push(OVEN.to_owned());
        seat0.extend(minors(0..6));
        assert_eq!(seat0.len(), 14, "seat 0 deals seven occupations and seven minors");
        let mut seat1 = occupations(6..13);
        seat1.extend(minors(6..13));
        assert_eq!(seat1.len(), 14, "seat 1 deals seven occupations and seven minors");

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![seat0, seat1],
            0,
        )
        .expect("the E130 + E064 game must set up");
        // The 2-person house starts with rooms at farm cells 0 and 5; adding
        // cells 1 and 2 gives four rooms, so the Wish for Children room check
        // passes for a 2-person household.
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        // Hand-rigged resources outside the event log (E130 setup precedent):
        // 2 clay so E064 is affordable at one clay less, and 1 grain so the
        // on-play bake can open.
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.grain = 1;
        if !game.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom) {
            game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        })
        .unwrap();
        crate::engine::action_grant_tests::take(&mut game, Space::Fishing);
        assert_eq!(game.public.active_player, 0);

        let step = game
            .apply_with_decisions(Action {
                space: Space::FamilyGrowthWithRoom,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(pending) = step else {
            panic!("E130 must open the discounted improvement offer");
        };
        assert_eq!(pending.player, 0);
        let PendingKind::DiscountedImprovementAction { options, .. } = &pending.kind else {
            panic!("expected the E130 discounted improvement offer");
        };
        let position = options
            .iter()
            .position(|option| matches!(option, MajorOrMinorOption::Minor { card_id, .. } if card_id == OVEN))
            .expect("E064 must be offered at one clay less");
        assert_eq!(
            match &options[position] {
                MajorOrMinorOption::Minor { cost, .. } => cost.get(&Good::Clay),
                _ => unreachable!("position is the E064 minor"),
            },
            Some(&1),
            "2 clay - 1 in the chosen material"
        );

        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .unwrap();

        // The discount played E064 through the canonical minor-play path, and
        // the AfterCardPlay scan opened the printed on-play bake of the new
        // oven with the Wish for Children space as its trigger label.
        let bake = game
            .pending()
            .expect("E064's on-play bake must open after the discount resolves");
        assert!(matches!(
            &bake.kind,
            PendingKind::GrantedAction {
                source_card,
                action,
                trigger_space,
                optional,
            } if source_card == OVEN
                && *action == crate::turn_flow_ops::GrantedActionKind::BakeBread
                && *trigger_space == Space::FamilyGrowthWithRoom
                && *optional
        ), "expected E064's optional Wish-for-Children bake grant, got {:?}", bake.kind);
        assert_eq!(bake.context["minor_oven_on_play"], serde_json::json!(true));
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|id| id == OVEN));
        assert_eq!(
            game.public.players[0].supply.clay, 1,
            "the printed one-clay reduction"
        );
        assert_eq!(game.public.players[0].family, 3, "the space's own family growth still runs");

        // The paused bake survives a save/reload and resolves once on the
        // restored game: 1 grain through the SimpleOven slot yields 3 food.
        let saved = game.save_json().expect("the paused bake must save");
        let mut restored = serde_json::from_str::<Game>(&saved).expect("the paused bake must reload");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        let food_before = restored.public.players[0].supply.food;
        restored
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources {
                    baking: vec![BakingSourceAllocation {
                        source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                        grain: 1,
                    }],
                }),
            })
            .expect("the on-play bake must resolve on the restored game");
        assert!(restored.pending.is_none(), "the bake decision is consumed");
        assert_eq!(restored.public.players[0].supply.grain, 0);
        assert_eq!(
            restored.public.players[0].supply.food,
            food_before + 3,
            "the SimpleOven slot bakes 1 grain into 3 food"
        );
        restored.validate().expect("the resolved game must stay valid");
    }
}
