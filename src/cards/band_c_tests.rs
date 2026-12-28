//! Unit tests extracted from `src/cards/band_c.rs`.

#[cfg(test)]
mod verified_band_c_tests {
    use super::super::super::*;
    use crate::model::Pasture;

    fn set() -> CardSet {
        CardSet {
            definitions: verified_band_c_cards(),
        }
    }

    fn field(crop: Option<Crop>, remaining: u8) -> Tile {
        Tile::Field { crop, remaining }
    }

    /// A final farm with no negative scoring component: two planted fields,
    /// three occupied pastures, no unused spaces, and no begging cards.
    fn zero_negative_player(id: usize) -> Player {
        let mut player = Player::new(id, 0);
        player.farm[1].tile = field(Some(Crop::Grain), 1);
        player.farm[2].tile = field(Some(Crop::Vegetable), 1);

        let pasture_cells = [vec![3, 4, 8, 9], vec![6, 7, 11, 12], vec![10, 13, 14]];
        for (pasture_id, cells) in (0_u8..).zip(&pasture_cells) {
            for &cell in cells {
                player.farm[cell].tile = Tile::Pasture { id: pasture_id };
            }
        }
        player.pastures = vec![
            Pasture {
                id: 0,
                cells: pasture_cells[0].clone(),
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
            Pasture {
                id: 1,
                cells: pasture_cells[1].clone(),
                animal: Some(Animal::Boar),
                quantity: 1,
            },
            Pasture {
                id: 2,
                cells: pasture_cells[2].clone(),
                animal: Some(Animal::Cattle),
                quantity: 1,
            },
        ];
        player
    }

    /// Play `id` through the production dispatch path
    /// (`play_validate_pay` + zone move + `dispatch_play`) at `round`.
    ///
    /// The legacy `play()` helper routes through
    /// `cards::apply_on_play_effects`, whose catch-all no-ops
    /// `OnPlayPlaceOnRoundSpaces` (it has no current round), so the
    /// future-round scheduling of C074/C077/C078/C079/C118 is only
    /// observable through the dispatcher — mirroring E135's helper in
    /// `band_e.rs` and Path 2 in `card_events::tests`.
    fn play_via_dispatch(set: &CardSet, player: &mut Player, id: &str, kind: CardKind, round: u8) {
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec![id.to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                id,
                kind,
                round,
                0,
            )
            .expect("play_validate_pay future-round card");
            crate::card_zones::play_from_hand(&mut ctx, 0, id)
                .expect("play_from_hand future-round card");
            crate::card_events::dispatch_play(
                set,
                0,
                id,
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                kind == CardKind::MinorImprovement,
            )
            .expect("dispatch_play future-round card");
        }
        assert!(
            pending.is_none(),
            "{id} must not create a pending decision at play time"
        );
        *player = players[0].clone();
    }

    #[test]
    fn c135_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = set();
        let card = set.definition("C135").expect("C135 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(1, 1), (3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
                build_fences_action: false,
            }));
        assert!(card.effects.contains(&CardEffect::EndGameBonus {
            rule: ScoreBonusRule::NoNegativePoints,
        }));

        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 1),
            (13, 1),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            play_via_dispatch(&set, &mut player, "C135", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "C135 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "C135 must not build a pasture");
        }
    }

    #[test]
    fn c135_awards_all_and_only_players_without_negative_points() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "TEST_NEGATIVE_PRINTED".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: -1,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "TEST_HAND_PENALTY".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 7,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MinusPerHandCard,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]);

        let mut holder = zero_negative_player(0);
        holder.played_cards.push("C135".to_owned());
        let qualifying_other = zero_negative_player(1);

        let mut begging = zero_negative_player(2);
        begging.begging = 1;

        let mut missing_category = zero_negative_player(3);
        missing_category.farm[2].tile = field(None, 0);

        let mut negative_printed = zero_negative_player(4);
        negative_printed
            .played_cards
            .push("TEST_NEGATIVE_PRINTED".to_owned());
        negative_printed.card_points = 5; // Positive aggregate must not conceal -1 printed VP.

        let mut negative_owner_bonus = zero_negative_player(5);
        negative_owner_bonus
            .played_cards
            .push("TEST_HAND_PENALTY".to_owned());
        negative_owner_bonus.card_points = 7;

        let players = vec![
            holder,
            qualifying_other,
            begging,
            missing_category,
            negative_printed,
            negative_owner_bonus,
        ];
        let mut inputs = crate::score::ScoringInput::with_uniform_hand_len(&players, 0);
        inputs[5] = crate::score::ScoringInput::new(&players[5], 1);
        assert_eq!(
            compute_cross_player_end_game_bonuses(&inputs, &set.definitions),
            vec![3, 3, 0, 0, 0, 0]
        );

        let standings = crate::score::standings_with_cards(&inputs, &set).unwrap();
        assert_eq!(standings.scores[0].categories["cross_player_card_bonus"], 3);
        assert_eq!(standings.scores[1].categories["cross_player_card_bonus"], 3);
        for score in &standings.scores[2..] {
            assert!(!score.categories.contains_key("cross_player_card_bonus"));
        }
    }

    #[test]
    fn c135_checks_b133_scoring_gain_before_negative_categories() {
        let mut set = set();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|card| card.id == "B133"),
        );

        let mut village_peasant = zero_negative_player(0);
        village_peasant.farm[2].tile = field(None, 0);
        village_peasant.improvements.push(Improvement::Fireplace2);
        village_peasant.played_cards.extend([
            "B133".to_owned(),
            "C033".to_owned(), // One played minor improvement.
        ]);

        let mut constable = zero_negative_player(1);
        constable.played_cards.push("C135".to_owned());
        let third = zero_negative_player(2);
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(
                &[village_peasant, constable, third],
                0,
            ),
            &set,
        )
        .unwrap();

        assert_eq!(standings.scores[0].categories["vegetables"], 1);
        assert_eq!(standings.scores[0].categories["cross_player_card_bonus"], 3);
    }

    // --- C140 包装の達人 (Packaging Artist) ---
    //
    // Printed body (ledger card_text / data/bga-card-specs/C140.json): a 3+
    // player occupation with no cost and 0 points; on play, gain 1 grain;
    // whenever the owner may take a Minor Improvement action, they may take a
    // Bake Bread action instead (B5 V05 SubstituteBakeBread, optional).

    /// The definition mirrors the printed body recorded in
    /// `data/bga-card-specs/C140.json`.
    #[test]
    fn c140_definition_matches_printed_body_and_spec() {
        let set = set();
        let card = set.definition("C140").expect("C140 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card.effects.contains(&CardEffect::OnPlayGain {
            good: Good::Grain,
            amount: 1,
        }));

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("C140.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/C140.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C140 spec is valid JSON");
        assert_eq!(spec["card_id"], "C140");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "grain");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
        assert_eq!(spec["effects"][1]["trigger"], "replace_action");
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"]["kind"],
            "substitute_action"
        );
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"]["original"],
            "minor_improvement"
        );
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"]["replacement"],
            "bake_bread"
        );
    }

    /// Spec test case `C140-on-play`: the production dispatch play path
    /// (`play_validate_pay` + zone move + `dispatch_play`) grants exactly 1
    /// grain and registers the persistent substitute rule.
    #[test]
    fn c140_on_play_gains_one_grain_and_registers_the_substitute_rule() {
        let set = set();
        let mut player = Player::new(0, 0);
        play_via_dispatch(&set, &mut player, "C140", CardKind::Occupation, 1);
        assert_eq!(player.supply.grain, 1, "C140-on-play: exactly 1 grain");
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.played_cards, vec!["C140"]);
        assert_eq!(
            player.alternative_action_rules,
            vec![crate::alt_action_access::AlternativeActionRule::c140_packaging_artist()],
            "the play registers the persistent substitute-bake-bread rule"
        );
    }

    /// Spec test case `C140-substitute-bake-bread`: after the canonical play
    /// path (`cards::play`, which routes the on-play hook) the owner's Minor
    /// Improvement action may be replaced by a Bake Bread action. Executing
    /// the substitute bakes the standing grain (1 -> 5 food with the Clay
    /// Oven), declining leaves the supply untouched, and non-improvement
    /// triggers never offer the substitution.
    #[test]
    fn c140_substitute_bake_bread_replaces_a_minor_improvement_action() {
        use crate::alt_action_access::{
            execute_alternative_action, legal_alternative_actions, ActionSourceKind,
            AlternativeActionOutcome,
        };

        let set = set();
        let mut hand = vec!["C140".to_owned()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C140", CardKind::Occupation, 1, 0)
            .expect("C140 must be playable as a normal occupation");
        assert_eq!(p.supply.grain, 1, "C140-on-play: exactly 1 grain");
        // The on-play grain plus a Clay Oven make the substitute Bake Bread
        // action executable.
        p.improvements.push(Improvement::ClayOven);

        let legal = legal_alternative_actions(&p, ActionSourceKind::MinorImprovement);
        assert_eq!(legal.len(), 1, "the substitute option is offered");
        assert_eq!(legal[0].card_id, "C140");
        assert_eq!(legal[0].replacement, ActionSourceKind::BakeBread);
        assert!(legal[0].optional, "the substitution may be declined");

        // Non-improvement triggers never offer the substitution.
        assert!(legal_alternative_actions(&p, ActionSourceKind::Occupation).is_empty());
        assert!(legal_alternative_actions(&p, ActionSourceKind::PlayMinorEffect).is_empty());

        // Declining keeps the supply exactly as it was.
        let declined = execute_alternative_action(&mut p, ActionSourceKind::MinorImprovement, None)
            .expect("declining an optional substitution succeeds");
        assert_eq!(declined, AlternativeActionOutcome::Declined);
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 0);

        // Executing the substitute Bake Bread action bakes the grain.
        let baked = execute_alternative_action(&mut p, ActionSourceKind::MinorImprovement, Some(0))
            .expect("the substitute Bake Bread action executes");
        assert_eq!(
            baked,
            AlternativeActionOutcome::BakedBread {
                card_id: "C140".into(),
                grain_baked: 1,
                food_gained: 5,
            },
            "1 grain -> 5 food with the Clay Oven"
        );
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 5);
    }

    /// Production guard: a real 3-player Lessons play (`Game::apply`) grants
    /// the grain and registers the substitute rule on the running game, so
    /// the substitution is actionable through the engine API and not only in
    /// the projection/unit layer.
    #[test]
    fn c140_production_lessons_play_gains_grain_and_registers_the_substitute_rule() {
        use crate::alt_action_access::{ActionSourceKind, AlternativeActionOutcome};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        // 3-player fixture (C140 is a 3-4p occupation): the band-C pool minus
        // the cards that project away entirely at 3 players
        // (MinimumPlayers(4)), padded with inert dummies so the validated
        // 7+7 initial deal holds for all three seats.
        let mut definitions: Vec<CardDefinition> = verified_band_c_cards()
            .into_iter()
            .filter(|c| {
                !c.effects.iter().any(|e| {
                    matches!(
                        e,
                        CardEffect::Prerequisite {
                            rule: CardRequirement::MinimumPlayers(min)
                        } if *min > 3
                    )
                })
            })
            .collect();
        let minors = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .count();
        for i in 0..(21usize.saturating_sub(minors)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("M9X{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let occupations = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .count();
        for i in 0..(21usize.saturating_sub(occupations)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("O9X{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let set = CardSet { definitions };
        let mut minors_all: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occs_all: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occs_all.retain(|id| id != "C140");
        let mut hands: Vec<Vec<String>> = Vec::new();
        for seat in 0..3 {
            let mut hand: Vec<String> = minors_all.drain(..7).collect();
            let mut occs: Vec<String> = occs_all.drain(..7).collect();
            if seat == 0 {
                occs.insert(0, "C140".to_owned());
                occs.pop(); // keep exactly seven occupations
            }
            hand.extend(occs);
            assert_eq!(
                hand.len(),
                14,
                "seat {seat} holds seven minors + seven occupations"
            );
            hands.push(hand);
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C140 3-player game setup");
        let grain_before = game.public.players[0].supply.grain;

        // The normal occupation play (Lessons, no fee with 0 occupations).
        game.apply(Action {
            space: crate::model::Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C140".into(),
            },
        })
        .expect("C140 must be playable as a normal occupation at 3 players");

        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, grain_before + 1, "C140-on-play: 1 grain");
        assert!(
            p0.played_cards.iter().any(|id| id == "C140"),
            "the card is registered in the played area"
        );
        assert_eq!(
            p0.alternative_action_rules,
            vec![crate::alt_action_access::AlternativeActionRule::c140_packaging_artist()],
            "the engine play registers the substitute-bake-bread rule"
        );

        // The substitution is actionable in the running game: with a Clay
        // Oven the substitute Bake Bread option is legal and bakes the
        // on-play grain (1 -> 5 food).
        game.public.players[0]
            .improvements
            .push(Improvement::ClayOven);
        let food_before_bake = game.public.players[0].supply.food;
        let legal = game.legal_alternative_actions(0, ActionSourceKind::MinorImprovement);
        assert_eq!(legal.len(), 1, "the substitute option is offered in-game");
        assert_eq!(legal[0].card_id, "C140");
        let outcome = game
            .execute_alternative_action(0, ActionSourceKind::MinorImprovement, Some(0))
            .expect("the substitute Bake Bread action executes in-game");
        assert_eq!(
            outcome,
            AlternativeActionOutcome::BakedBread {
                card_id: "C140".into(),
                grain_baked: 1,
                food_gained: 5,
            }
        );
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(
            game.public.players[0].supply.food,
            food_before_bake + 5,
            "the substitute bake gains exactly 5 food"
        );
    }

    #[test]
    fn c076_requires_three_occupations_and_costs_three_wood() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "occ1".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ2".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ3".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ]);
        let card = set.definition("C076").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3)]);
        assert_eq!(card.points, 0);
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        assert!(!can_play(&set, card, &p, 1, 0));
        p.played_cards
            .extend(["occ1".to_string(), "occ2".to_string(), "occ3".to_string()]);
        assert!(can_play(&set, card, &p, 1, 0));
        // 支払えなければ出せない。
        p.supply.wood = 2;
        assert!(!can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn c076_gains_two_wood_on_each_wood_accumulation_space() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("C076".into());
        after_worker(&set, &mut p, Space::Forest).unwrap();
        assert_eq!(p.supply.wood, 2);
        after_worker(&set, &mut p, Space::Copse).unwrap();
        assert_eq!(p.supply.wood, 4);
        after_worker(&set, &mut p, Space::Grove).unwrap();
        assert_eq!(p.supply.wood, 6);
        // 木材累積スペース以外では発動しない。
        after_worker(&set, &mut p, Space::ClayPit).unwrap();
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.wood, 6);
        assert_eq!(p.supply.clay, 0);
    }

    #[test]
    fn c106_gains_three_food_on_play_and_no_cost() {
        let set = set();
        let card = set.definition("C106").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C106".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C106", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.played_cards, vec!["C106"]);
    }

    #[test]
    fn c106_food_per_vegetable_harvested_in_field_phase() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("C106".into());
        // 野菜畑2（生育中）＋麦畑1 → 野菜2に対して食料2。
        p.farm[1].tile = field(Some(Crop::Vegetable), 2);
        p.farm[2].tile = field(Some(Crop::Vegetable), 1);
        p.farm[3].tile = field(Some(Crop::Grain), 3);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 2);
        // 野菜畑が空なら追加食料なし。
        let mut q = Player::new(0, 0);
        q.played_cards.push("C106".into());
        q.farm[1].tile = field(Some(Crop::Grain), 2);
        q.farm[2].tile = field(None, 0);
        harvest_field_rewards(&set, &mut q).unwrap();
        assert_eq!(q.supply.food, 0);
    }

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/C106.json` (no cost, on play gain 3 food, each
    /// harvest field phase gain 1 food per vegetable taken from the fields,
    /// 0 points). The spec JSON plus the ledger card text are the source of
    /// truth for this comparison.
    #[test]
    fn c106_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("C106.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/C106.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C106 spec is valid JSON");
        assert_eq!(spec["card_id"], "C106");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2, "on-play gain plus harvest field gain");
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[0]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[0]["steps"][0]["params"]["amount"], 3);
        assert_eq!(effects[1]["trigger"], "harvest_field_phase");
        assert_eq!(effects[1]["conditions"][0]["predicate"], "harvested_from");
        assert_eq!(effects[1]["conditions"][0]["params"]["source"], "field");
        assert_eq!(effects[1]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[1]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[1]["steps"][0]["params"]["amount"], 1);

        let set = set();
        let card = set.definition("C106").expect("C106 is in the band C pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::VegetablesHarvested,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            "definition mirrors the printed body in C106.json"
        );
    }

    #[test]
    fn c111_has_no_cost_and_zero_points() {
        let set = set();
        let card = set.definition("C111").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C111".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C111", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.played_cards, vec!["C111"]);
    }

    #[test]
    fn c113_has_no_cost_and_zero_points() {
        let set = set();
        let card = set.definition("C113").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterHarvestOptionalExchange {
                    cost: Good::Food,
                    cost_amount: 2,
                    gain: Good::Vegetable,
                    gain_amount: 1,
                },
            ]
        );
    }

    // Spec contract C113-normal: playing the card grants exactly 1 grain and
    // costs nothing beyond the (empty) printed play cost.
    #[test]
    fn c113_on_play_gains_one_grain() {
        let set = set();
        let mut hand = vec!["C113".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.food = 3;
        play(&set, &mut hand, &mut p, "C113", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.played_cards, vec!["C113"]);
    }

    #[test]
    fn c116_on_play_gains_one_wood_and_is_playable_without_cost() {
        let set = set();
        let card = set.definition("C116").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C116".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C116", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.played_cards, vec!["C116"]);
    }

    #[test]
    fn band_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "C074", "C076", "C077", "C078", "C079", "C106", "C111", "C113", "C116", "C118", "C017",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn c006_costs_one_food_and_has_zero_points() {
        let set = set();
        let card = set.definition("C006").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn c006_requires_one_occupation_and_one_food() {
        let mut set = set();
        let card_id = "C006".to_string();
        // No occupation played → cannot play even with food
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        let card = set.definition(&card_id).unwrap();
        assert!(!can_play(&set, card, &p, 1, 0));
        // One occupation played → can play
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        let card = set.definition(&card_id).unwrap();
        assert!(can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn c006_places_stone_on_each_empty_field() {
        let mut set = set();
        let card_id = "C006".to_string();
        let mut p = Player::new(0, 0);
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        p.supply.food = 1;
        // 2 empty fields + 1 occupied field
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut hand = vec!["C006".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            &card_id,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // Each empty field gets 1 stone
        assert_eq!(p.farm[0].field_stones, 1);
        assert_eq!(p.farm[1].field_stones, 1);
        // Occupied field gets no stone
        assert_eq!(p.farm[2].field_stones, 0);
    }

    #[test]
    fn c006_zero_empty_fields_places_no_stones() {
        let mut set = set();
        let card_id = "C006".to_string();
        let mut p = Player::new(0, 0);
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        p.supply.food = 1;
        // No empty fields
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // All fields occupied — no empty field to place stones on
        let mut hand = vec!["C006".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            &card_id,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // No empty field means nothing placed
        assert_eq!(p.farm[2].field_stones, 0);
    }

    #[test]
    fn c006_stones_harvested_at_next_field_phase() {
        let set = set();
        let mut p = Player::new(0, 0);
        // 3 stones already on fields
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[0].field_stones = 3;
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].field_stones = 0;
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 0;
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.stone, 3);
        // Stones consumed after harvest
        assert_eq!(p.farm[0].field_stones, 0);
    }

    #[test]
    fn c007_costs_one_wood_and_has_zero_points() {
        let set = set();
        let card = set.definition("C007").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn c007_requires_one_pasture() {
        let set = set();
        let card = set.definition("C007").unwrap();
        // No pastures → cannot play
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        assert!(!can_play(&set, card, &p, 1, 0));
        // One pasture → can play
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        assert!(can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn c007_choice_gain_flat_three_food() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // First option (flat) applied: 3 food
        assert_eq!(p.supply.food, 3);
        // Sheep kept
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn c007_choice_gain_per_sheep() {
        // Custom card definition with per_sheep option first
        let mut set = set();
        set.definitions.retain(|c| c.id != "C007");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "C007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 1,
                            per_animal: Some(Animal::Sheep),
                        },
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 3,
                            per_animal: None,
                        },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![],
            animal: Some(Animal::Sheep),
            quantity: 4,
        });
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // per_sheep: 1 food per sheep × 4 sheep = 4 food
        assert_eq!(p.supply.food, 4);
        assert_eq!(p.animal_count(Animal::Sheep), 4);
    }

    #[test]
    fn c007_choice_gain_zero_sheep() {
        // Custom card definition with per_sheep option first
        let mut set = set();
        set.definitions.retain(|c| c.id != "C007");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "C007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 1,
                            per_animal: Some(Animal::Sheep),
                        },
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 3,
                            per_animal: None,
                        },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        // No sheep — zero-sheep case
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // per_sheep: 1 food per sheep × 0 sheep = 0 food
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn c083_has_negative_three_points_and_no_cost() {
        let set = set();
        let card = set.definition("C083").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, -3);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Cattle,
                amount: 2,
            }]
        );
    }

    #[test]
    fn c147_has_zero_points_and_no_cost() {
        let set = set();
        let card = set.definition("C147").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::AfterWorkerGainAnimal {
                space: Space::CattleMarket,
                animal: Animal::Cattle,
                amount: 1,
            }]
        );
    }
    #[test]
    fn c017_requires_exactly_three_fields() {
        let set = set();
        let card = set.definition("C017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(3)
            }
        )));
    }

    #[test]
    fn c017_fails_with_less_than_three_fields() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // Only 2 fields
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(result.is_err(), "C017 should fail with <3 fields");
    }

    #[test]
    fn c017_plows_non_adjacent_field_when_exactly_three() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // Exactly 3 fields at positions 1, 2, 3
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 4, "C017 should plow 1 additional field");
        // New field is placed at first available empty cell (position 4 is adjacent to 3)
        // adjacent=false means adjacency is NOT REQUIRED, not that it MUST be non-adjacent
        let new_field_pos = p
            .farm
            .iter()
            .enumerate()
            .find(|(i, c)| {
                ![1, 2, 3].contains(i)
                    && matches!(
                        c.tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
            })
            .map(|(i, _)| i)
            .expect("new field should exist");
        // First available cell is position 4 (adjacent to field at 3) - this is valid since adjacent=false
        assert_eq!(
            new_field_pos, 4,
            "C017 places field at first available empty cell"
        );
    }

    #[test]
    fn c017_fails_with_more_than_three_fields() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // 4 fields
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(result.is_err(), "C017 should fail with >3 fields");
    }

    /// Pad the verified band-C pool up to the validated deck size (7 cards
    /// of each kind per player) with inert dummy definitions so the contract
    /// cases can drive the production `Game::apply` path.
    fn production_definitions() -> Vec<CardDefinition> {
        // 2-player fixture: cards whose MinimumPlayers prerequisite exceeds the
        // two seats have no active effects here, so `projected_for_players`
        // would reject them (C142). Same convention as
        // `audit_p2_1_exhaustive_tests::all_registry_cards_driven_through_production_paths`.
        let mut definitions: Vec<CardDefinition> = verified_band_c_cards()
            .into_iter()
            .filter(|c| {
                !c.effects.iter().any(|e| {
                    matches!(
                        e,
                        CardEffect::Prerequisite {
                            rule: CardRequirement::MinimumPlayers(min)
                        } if *min > 2
                    )
                })
            })
            .collect();
        let minors = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .count();
        for i in 0..(14usize.saturating_sub(minors)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("M9X{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let occupations = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .count();
        for i in 0..(14usize.saturating_sub(occupations)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("O9X{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        definitions
    }

    /// Deal a deterministic, valid hand: seat 0 holds the band-C minors and
    /// occupations it needs (with `focus` injected over a dummy), seat 1
    /// holds dummies.
    fn production_hands(focus: &str) -> Vec<Vec<String>> {
        let definitions = production_definitions();
        let band_minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id.starts_with('C'))
            .map(|c| c.id.clone())
            .collect();
        let band_occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id.starts_with('C'))
            .map(|c| c.id.clone())
            .collect();
        let dummy_minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id.starts_with("M9X"))
            .map(|c| c.id.clone())
            .collect();
        let dummy_occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id.starts_with("O9X"))
            .map(|c| c.id.clone())
            .collect();

        // Deal up to seven real band-C cards of each kind per seat (always
        // placing `focus` in seat 0), then top any remaining slots up to seven
        // per seat from the generated dummy pool. Capping each seat at seven
        // keeps the two-player deal valid even as band-C grows past 14 minors
        // or 14 occupations.
        let mut minors0: Vec<String> = vec![focus.to_string()];
        let mut minors1: Vec<String> = Vec::new();
        let mut occs0: Vec<String> = Vec::new();
        let mut occs1: Vec<String> = Vec::new();
        // Two-seat minor split computed from the pool size (adding C061
        // grew the pool past the old fixed take(5)): seat 0 keeps the focus
        // plus enough minors to leave seat 1 at most seven, capped so seat 0
        // itself stays within seven real minors plus dummy top-ups.
        let remaining_minors = band_minors.iter().filter(|id| id.as_str() != focus).count();
        let seat0_take = remaining_minors.saturating_sub(7).min(6);
        let mut minors = band_minors.into_iter().filter(|id| id != focus);
        minors0.extend(minors.by_ref().take(seat0_take));
        minors1.extend(minors.take(7));
        let mut occs = band_occs.into_iter();
        occs0.extend(occs.by_ref().take(7));
        occs1.extend(occs.take(7));
        let mut dummy_minors = dummy_minors.into_iter();
        while minors0.len() < 7 {
            minors0.push(
                dummy_minors
                    .next()
                    .expect("dummy minor pool must top seat 0 up to seven"),
            );
        }
        while minors1.len() < 7 {
            minors1.push(
                dummy_minors
                    .next()
                    .expect("dummy minor pool must top seat 1 up to seven"),
            );
        }
        let mut dummy_occs = dummy_occs.into_iter();
        while occs0.len() < 7 {
            occs0.push(
                dummy_occs
                    .next()
                    .expect("dummy occupation pool must top seat 0 up to seven"),
            );
        }
        while occs1.len() < 7 {
            occs1.push(
                dummy_occs
                    .next()
                    .expect("dummy occupation pool must top seat 1 up to seven"),
            );
        }
        minors0.extend(occs0);
        minors1.extend(occs1);
        assert_eq!(
            minors0.len(),
            14,
            "seat 0 must hold seven minors + seven occupations"
        );
        assert_eq!(
            minors1.len(),
            14,
            "seat 1 must hold seven minors + seven occupations"
        );
        vec![minors0, minors1]
    }

    #[test]
    fn c006_production_path_places_stones_and_passes_left() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        // band_c pool + a played occupation to satisfy the prerequisite.
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006"),
        )
        .unwrap();
        let p = &mut game.public.players[0];
        // Prerequisite: one played occupation (from the dealt hand).
        let occ = game.cards.hands[0]
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .expect("seat 0 holds occupations");
        game.cards.hands[0].retain(|id| id != &occ);
        p.played_cards.push(occ.clone());
        p.supply.food = 1;
        // Contract case C006-normal setup: 2 empty fields + 1 occupied.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        game.validate_action(&action).unwrap();
        game.apply(action).unwrap();

        let owner = &game.public.players[0];
        // Contract: stones_on_fields == 2, occupied field got none.
        assert_eq!(owner.farm[0].field_stones, 1);
        assert_eq!(owner.farm[1].field_stones, 1);
        assert_eq!(owner.farm[2].field_stones, 0);
        // Cost paid: food 1 -> 0.
        assert_eq!(owner.supply.food, 0);
        // Contract: post_play destination = left_neighbor_hand. Two players:
        // the left neighbor of seat 0 is seat 1.
        assert!(
            !owner.played_cards.iter().any(|c| c == "C006"),
            "C006 must not stay in front of the owner"
        );
        assert!(
            game.cards.hands[1].iter().any(|c| c == "C006"),
            "C006 must be in the left neighbor's hand"
        );
        // The occupation stays in front of the owner.
        assert!(owner.played_cards.iter().any(|c| c == &occ));
    }

    #[test]
    fn c006_production_path_harvests_stones_at_field_phase() {
        use crate::model::{Config, Game};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006"),
        )
        .unwrap();
        let p = &mut game.public.players[0];
        // Contract case C006-harvest setup: 3 stones standing on fields.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[0].field_stones = 3;
        let stone_before = p.supply.stone;
        game.public.round = 4; // a field-phase (harvest) round
        game.harvest_fields().unwrap();
        let p = &game.public.players[0];
        // Contract: owner_stone_delta == 3 and the fields are cleared.
        assert_eq!(p.supply.stone, stone_before + 3);
        assert_eq!(p.farm[0].field_stones, 0);
    }

    #[test]
    fn c007_production_path_choice_flat_and_per_sheep() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let hands = production_hands("C007");
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            hands,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            // Contract prerequisites: pasture_count == 1. Build legal,
            // edge-connected fenced pastures on cells 10 and 11.
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[11].tile = Tile::Pasture { id: 1 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.supply.wood = 1;
            // Contract case C007-flat setup: 1 sheep.
            p.pastures.push(Pasture {
                id: 1,
                cells: vec![11],
                animal: Some(Animal::Sheep),
                quantity: 1,
            });
            let mut fences = crate::model::pasture_border(&[10]);
            fences.extend(crate::model::pasture_border(&[11]));
            p.fences = fences;
        }
        // Plain PlayMinor must fail closed for the choice card.
        let plain = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C007".into(),
            },
        };
        assert!(game.apply(plain).is_err());

        // Choice index 0 = flat 3 food.
        let food_before = game.public.players[0].supply.food;
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 0,
            },
        };
        game.apply(action).unwrap();
        let owner = &game.public.players[0];
        // Contract C007-flat: food_delta == 3, sheep kept.
        assert_eq!(owner.supply.food, food_before + 3);
        assert_eq!(owner.animal_count(Animal::Sheep), 1);
        assert_eq!(owner.supply.wood, 0);
        // Post-play pass.
        assert!(!owner.played_cards.iter().any(|c| c == "C007"));
        assert!(game.cards.hands[1].iter().any(|c| c == "C007"));
    }

    #[test]
    fn c007_production_path_per_sheep_and_zero_sheep() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        // 4 sheep case: per_sheep option (index 1) grants 4 food.
        let hands = production_hands("C007");
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            hands,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            // One two-cell pasture: capacity 2 cells * 2 = 4 slots for the
            // 4 sheep, and pasture_count == 1 satisfies the prerequisite.
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[11].tile = Tile::Pasture { id: 0 };
            p.supply.wood = 1;
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10, 11],
                animal: Some(Animal::Sheep),
                quantity: 4,
            });
            p.fences = crate::model::pasture_border(&[10, 11]);
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 1,
            },
        };
        let food_before = game.public.players[0].supply.food;
        game.apply(action).unwrap();
        // Contract C007-per-sheep: food_delta == 4, sheep kept.
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);

        // Out-of-range option fails closed.
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C007"),
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.fences = crate::model::pasture_border(&[10]);
            p.supply.wood = 1;
        }
        let bad = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 2,
            },
        };
        assert!(game.apply(bad).is_err());

        // Contract C007-zero-sheep: per_sheep with 0 sheep -> 0 food (playable).
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C007"),
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.fences = crate::model::pasture_border(&[10]);
            p.supply.wood = 1;
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 1,
            },
        };
        let food_before = game.public.players[0].supply.food;
        game.apply(action).unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before);
    }

    #[test]
    fn c006_zero_empty_fields_production_path_still_playable() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006"),
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            let occ = game.cards.hands[0]
                .iter()
                .find(|id| {
                    game.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation)
                })
                .cloned()
                .expect("seat 0 holds occupations");
            game.cards.hands[0].retain(|id| id != &occ);
            p.played_cards.push(occ);
            p.supply.food = 1;
            // Contract case C006-zero-empty: no empty fields (3 occupied).
            p.farm[0].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            p.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        // Contract: play_allowed with zero empty fields, stones_on_fields == 0.
        game.apply(action).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.farm[0].field_stones, 0);
        assert_eq!(owner.farm[1].field_stones, 0);
        assert_eq!(owner.farm[2].field_stones, 0);
        // Still consumed cost + passed left.
        assert_eq!(owner.supply.food, 0);
        assert!(!owner.played_cards.iter().any(|c| c == "C006"));
        assert!(game.cards.hands[1].iter().any(|c| c == "C006"));
    }

    #[test]
    fn c006_prerequisite_enforced_on_production_path() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006"),
        )
        .unwrap();
        game.public.players[0].supply.food = 1;
        // No occupation played: the contract's prerequisite must reject.
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        assert!(game.apply(action).is_err());
        // Also fails without the food cost.
        let mut game = Game::with_cards_and_hands(
            Config::default(),
            CardSet {
                definitions: production_definitions(),
            },
            production_hands("C006"),
        )
        .unwrap();
        game.public.players[0].supply.wood = 1; // wrong good
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        assert!(game.apply(action).is_err());
    }

    /// C059 end-game scoring: the 5th vegetable scores 1 point and the 6th
    /// another (1 at 5+, 2 at 6+); fewer than 5 scores nothing.
    #[test]
    fn c059_end_game_scores_fifth_and_sixth_vegetable() {
        let set = set();
        let score_with_veg = |vegetables: u32| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C059".into());
            p.supply.vegetable = vegetables;
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0))
        };
        assert_eq!(score_with_veg(0), 0);
        assert_eq!(score_with_veg(4), 0, "4 vegetables: no bonus");
        assert_eq!(score_with_veg(5), 1, "5th vegetable: 1 point");
        assert_eq!(score_with_veg(6), 2, "6th vegetable: 2 points total");
        assert_eq!(score_with_veg(9), 2, "extra vegetables add nothing");
    }

    /// C059 has no end-game bonus when it is not in the played area.
    #[test]
    fn c059_end_game_requires_owned_card() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.supply.vegetable = 6;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );

        // Planted vegetables do not score without the card either.
        p.supply.vegetable = 0;
        for cell in &mut p.farm[1..=3] {
            cell.tile = field(Some(Crop::Vegetable), 2);
        }
        assert_eq!(p.total_crop(Crop::Vegetable), 6);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
    }

    /// C059 definition: minor improvement, 2 stone + 1 vegetable, 2 printed
    /// points, no prerequisite, one 1 vegetable -> 5 food feeding exchange and
    /// the 5th/6th vegetable end-game rule.
    #[test]
    fn c059_definition_matches_the_printed_cost_points_and_effects() {
        let set = set();
        let def = set.definition("C059").expect("C059 missing from band_c");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Stone, 2), (Good::Vegetable, 1)]);
        assert_eq!(def.points, 2);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects.len(),
            2,
            "no prerequisite or other effect is printed"
        );
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Vegetable, 1)]
                    && options[0].receive_food == 5
                    && options[0].receive_points == 0
                    && !options[0].take_field_grain
                    && !options[0].receive_animal
        )));
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::VegetablesFifthSixth
            }
        )));
    }

    /// Contract cases `C059-score-field-5th`, `C059-score-field-6th` and
    /// `C059-score-field-cap`: vegetables still on farm fields are scored
    /// together with the supply, like the ordinary vegetable category. Grain
    /// never counts.
    #[test]
    fn c059_end_game_counts_vegetables_left_on_farm_fields() {
        let set = set();
        let bonus = |supply: u32, planted: &[u8]| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C059".into());
            p.supply.vegetable = supply;
            p.supply.grain = 6;
            p.farm[14].tile = field(Some(Crop::Grain), 3);
            for (cell, &remaining) in (1..).zip(planted) {
                p.farm[cell].tile = field(Some(Crop::Vegetable), remaining);
            }
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0))
        };
        assert_eq!(bonus(0, &[]), 0, "grain alone scores nothing");
        assert_eq!(bonus(2, &[2]), 0, "4 in total: no bonus");
        assert_eq!(bonus(3, &[2]), 1, "the 5th vegetable is on a field");
        assert_eq!(bonus(4, &[1, 1]), 2, "5th and 6th are both on fields");
        assert_eq!(bonus(0, &[2, 2, 2]), 2, "fields alone reach the 6th");
        assert_eq!(bonus(6, &[2, 2]), 2, "10 in total stays at 2 points");
    }

    /// Contract case `C059-score-card-field`: a card that is a field holds
    /// scoring vegetables too, but its grain does not count.
    #[test]
    fn c059_end_game_counts_vegetables_on_card_fields() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };

        let set = set();
        let bonus = |crop: CardFieldCrop| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C059".into());
            p.supply.vegetable = 4;
            register_card_field(&mut p, CardFieldSpec::standard("E072")).unwrap();
            resow_card_field_free(&mut p, "E072", 0, crop).unwrap();
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0))
        };
        assert_eq!(bonus(CardFieldCrop::Vegetable), 2, "4 + 2 on the card");
        assert_eq!(bonus(CardFieldCrop::Grain), 0, "grain is not a vegetable");
    }

    /// Contract case `C059-score-b133`: B133 grants its vegetables at the
    /// start of scoring, so they can be the 5th or 6th vegetable of C059 and
    /// the bonus never disagrees with the ordinary vegetable category.
    #[test]
    fn c059_end_game_counts_vegetables_granted_by_b133_before_scoring() {
        use crate::model::Improvement;
        use crate::score::score_with_cards;

        let mut set = set();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|card| card.id == "B133"),
        );

        let mut p = Player::new(0, 0);
        p.played_cards.push("C059".into());
        p.played_cards.push("B133".into());
        p.supply.vegetable = 1;
        p.farm[1].tile = field(Some(Crop::Vegetable), 2);
        // 1 minor and 1 occupation but no major: B133 grants nothing.
        let without_set = score_with_cards(crate::score::ScoringInput::new(&p, 0), &set);
        assert_eq!(without_set.categories["vegetables"], 3);
        assert_eq!(without_set.categories["card_bonus"], 0);

        p.supply.vegetable = 2;
        assert_eq!(
            score_with_cards(crate::score::ScoringInput::new(&p, 0), &set).categories["card_bonus"],
            0
        );

        // One major completes the set: 2 supply + 2 field + 1 from B133 = 5.
        p.improvements.push(Improvement::Fireplace2);
        let with_set = score_with_cards(crate::score::ScoringInput::new(&p, 0), &set);
        assert_eq!(with_set.categories["vegetables"], 4);
        assert_eq!(with_set.categories["card_bonus"], 1);
    }

    /// Contract cases `C059-cook` and `C059-declined` through a full harvest:
    /// the owner turns exactly 1 vegetable into 5 food once, may decline, and
    /// a plan without the played card changes nothing.
    #[test]
    fn c059_feeding_exchange_is_optional_and_requires_the_played_card() {
        use crate::breeding::BreedingPlan;
        use crate::harvest::FeedingPlan;
        use crate::model::{Config, Game};

        let run = |owned: bool, cook: bool| {
            let mut game = Game::new(Config::default());
            game.replace_card_set(CardSet::new(
                verified_band_c_cards()
                    .into_iter()
                    .filter(|card| card.id == "C059")
                    .collect(),
            ));
            game.public.round = 4;
            for player in &mut game.public.players {
                player.supply.food = 4;
                player.supply.vegetable = 2;
            }
            if owned {
                game.public.players[0].played_cards.push("C059".into());
            }
            let mut feeding = vec![FeedingPlan::default(); 2];
            feeding[0].c059_cook = cook;
            let breeding: Vec<BreedingPlan> = game
                .public
                .players
                .iter()
                .map(BreedingPlan::simple)
                .collect();
            game.harvest(&feeding, &breeding)
                .expect("C059 harvest succeeds");
            let p = &game.public.players[0];
            assert_eq!(p.begging, 0);
            (p.supply.vegetable, p.supply.food)
        };
        // 2 adults eat the 4 stored food in every case.
        assert_eq!(run(true, true), (1, 5), "1 vegetable became 5 food");
        assert_eq!(run(true, false), (2, 0), "declining keeps both vegetables");
        assert_eq!(run(false, true), (2, 0), "no exchange without the card");
    }

    /// C033 緑化計画 (Greening Plan) end-game scoring: 2/4/5/6+ empty
    /// plowed fields score 1/2/3/5 bonus points; 0-1 empty fields score
    /// nothing and the tier never accumulates past 5.
    #[test]
    fn c033_end_game_scores_tiered_empty_fields() {
        let set = set();
        let bonus_with_empty = |empty: usize| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C033".into());
            for cell in p.farm.iter_mut().take(empty) {
                cell.tile = field(None, 0);
            }
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0))
        };
        assert_eq!(bonus_with_empty(0), 0);
        assert_eq!(bonus_with_empty(1), 0, "1 empty field: no bonus");
        assert_eq!(bonus_with_empty(2), 1, "2 empty fields: 1 point");
        assert_eq!(bonus_with_empty(3), 1, "3 empty fields: still 1 point");
        assert_eq!(bonus_with_empty(4), 2, "4 empty fields: 2 points");
        assert_eq!(bonus_with_empty(5), 3, "5 empty fields: 3 points");
        assert_eq!(bonus_with_empty(6), 5, "6 empty fields: 5 points");
        assert_eq!(bonus_with_empty(9), 5, "extra empty fields add nothing");
    }

    /// Planted fields are not empty for C033, and the card scores nothing
    /// while it is not in the played area.
    #[test]
    fn c033_planted_fields_and_unowned_card_do_not_score() {
        let set = set();
        let mut planted = Player::new(0, 0);
        planted.played_cards.push("C033".into());
        for cell in planted.farm.iter_mut().take(6) {
            cell.tile = field(Some(Crop::Grain), 1);
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&planted, 0)),
            0,
            "fields with a growing crop are not empty"
        );

        let mut unowned = Player::new(0, 0);
        for cell in unowned.farm.iter_mut().take(6) {
            cell.tile = field(None, 0);
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&unowned, 0)),
            0,
            "C033 must be in the played area to score"
        );
    }

    /// C033 is a 3-food minor improvement with 0 printed points whose only
    /// effect is the tiered empty-field end-game bonus.
    #[test]
    fn c033_definition_matches_printed_cost_and_effect() {
        let set = set();
        let card = set.definition("C033").expect("C033 missing from band_c");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 3)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::EmptyFieldsTiered
            }
        )));
    }

    #[test]
    fn c161_definition_has_no_cost_zero_points_and_four_player_guard() {
        let set = set();
        let card = set.definition("C161").expect("C161 missing from band_c");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
    }

    #[test]
    fn c161_empty_field_threshold_boundaries() {
        let set = set();
        let cases = [
            (0usize, 0u32),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 2),
            (5, 3),
            (6, 3),
        ];
        for (empty_count, expected_veg) in cases {
            let mut p = Player::new(0, 0);
            let mut hand = vec!["C161".to_string()];
            // Cells 0 and 5 are starting wood rooms; place fields on empty cells.
            let mut placed = 0usize;
            for cell in &mut p.farm {
                if placed == empty_count {
                    break;
                }
                if matches!(cell.tile, Tile::Empty) {
                    cell.tile = field(None, 0);
                    placed += 1;
                }
            }
            assert_eq!(placed, empty_count);
            play(&set, &mut hand, &mut p, "C161", CardKind::Occupation, 1, 0)
                .expect("C161 should be playable");
            assert_eq!(
                p.supply.vegetable, expected_veg,
                "C161 with {empty_count} empty fields should grant {expected_veg} vegetable(s)"
            );
        }
    }

    #[test]
    fn c161_sown_and_stone_fields_do_not_count_as_empty() {
        let set = set();
        let mut p = Player::new(0, 0);
        let mut hand = vec!["C161".to_string()];
        // 2 empty fields + 1 grain field + 1 vegetable field + 1 C006 stone field
        // = 5 total fields, but only 2 truly empty fields -> tier 1 (1 vegetable).
        p.farm[1].tile = field(None, 0);
        p.farm[2].tile = field(None, 0);
        p.farm[3].tile = field(Some(Crop::Grain), 3);
        p.farm[4].tile = field(Some(Crop::Vegetable), 2);
        p.farm[6].tile = field(None, 0);
        p.farm[6].field_stones = 1;

        play(&set, &mut hand, &mut p, "C161", CardKind::Occupation, 1, 0)
            .expect("C161 should be playable");
        assert_eq!(
            p.supply.vegetable, 1,
            "sown and stone-occupied fields must not count toward C161 empty-field tiers"
        );
    }

    #[test]
    fn c020_definition_has_round_9_gate_and_plow_field_after_farmland_or_cultivation() {
        let set = set();
        let card = set.definition("C020").expect("C020 missing from band_c");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3), (Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumRound(9)
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::Farmland, Space::Cultivation]
        )));
    }

    #[test]
    fn c020_round_9_prerequisite_blocks_earlier_rounds_and_allows_round_9() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        p.supply.food = 1;
        let mut hand = vec!["C020".to_string()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut p,
                "C020",
                CardKind::MinorImprovement,
                8,
                0
            )
            .is_err(),
            "C020 must not be playable before round 9"
        );
        assert_eq!(hand, vec!["C020".to_string()]);
        play(
            &set,
            &mut hand,
            &mut p,
            "C020",
            CardKind::MinorImprovement,
            9,
            0,
        )
        .expect("C020 must be playable in round 9");
        assert!(hand.is_empty());
        assert_eq!(p.played_cards, vec!["C020".to_string()]);
    }

    #[test]
    fn c020_plows_extra_field_on_farmland_and_cultivation_but_not_forest() {
        use crate::engine::{Action, Detail};
        use crate::model::Config;
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::Game;

        let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
        let c020 = set().definition("C020").expect("C020").clone();
        definitions.push(c020);
        let occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C020")
            .map(|c| c.id.clone())
            .collect();
        let mut hand0 = occs[0..7].to_vec();
        hand0.push("C020".to_string());
        hand0.extend(minors[0..6].iter().cloned());
        let mut hand1 = occs[7..14].to_vec();
        hand1.extend(minors[6..13].iter().cloned());

        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            vec![hand0, hand1],
            0,
        )
        .expect("C020 game setup");

        while g.public.round < 12 {
            g.start_round().expect("advance round");
        }
        g.public.players[0].supply.wood = 3;
        g.public.players[0].supply.food = 1;
        g.public.active_player = 0;

        let tr_play = g
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C020".to_string(),
                },
            })
            .expect("play C020 at round 9");
        assert_eq!(tr_play, Transition::Completed);

        // Forest must not trigger C020.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_forest = g
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action");
        assert_eq!(tr_forest, Transition::Completed);

        // Farmland triggers C020 optional plow 1 extra field.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_farmland = g
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland action");
        let valid_len = match tr_farmland {
            Transition::Paused(ref p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    valid_sites,
                    ..
                } => {
                    assert_eq!(source_card, "C020");
                    assert_eq!(*amount, 1);
                    valid_sites.len()
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for C020 on Farmland, got {other:?}"),
        };
        assert!(valid_len >= 1);
        g.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve C020 plow on Farmland");

        // Cultivation triggers C020 optional plow 1 extra field as well.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_cultivation = g
            .apply_with_decisions(Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: Some(3),
                    plantings: vec![],
                },
            })
            .expect("cultivation action");
        assert!(matches!(tr_cultivation, Transition::Paused(_)));
        g.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve C020 plow on Cultivation");

        let field_count = g.public.players[0]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count();
        assert_eq!(field_count, 4, "2 base plows + 2 C020 bonus plows");
    }

    #[test]
    fn c112_purchase_precedes_the_action_and_is_optional_each_time() {
        use crate::engine::{Action, Detail, Plant};
        use crate::model::{Config, Game};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                seed: 7,
                ..Config::default()
            },
            CardSet {
                definitions: production_definitions(),
            },
            production_hands("C006"),
            0,
        )
        .unwrap();
        while game.public.round < 12 {
            game.start_round().unwrap();
        }
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("C112".into());
        game.public.players[0].supply.food = 1;
        let farmland = Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        };
        let mut broke = game.clone();
        broke.public.players[0].supply.food = 0;
        assert_eq!(
            broke.apply_with_decisions(farmland.clone()).unwrap(),
            Transition::Completed
        );
        assert_eq!(broke.public.players[0].supply.grain, 0);
        assert_eq!(
            game.clone()
                .apply_with_decisions(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                })
                .unwrap(),
            Transition::Completed
        );
        let initial = game.clone();
        for action in [
            farmland,
            Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: Some(1),
                    plantings: vec![],
                },
            },
        ] {
            let mut staged = initial.clone();
            assert!(matches!(
                staged.apply_with_decisions(action).unwrap(),
                Transition::Paused(p) if matches!(
                    &p.kind,
                    PendingKind::BeforeWorkerExchange { source_card, .. } if source_card == "C112"
                )
            ));
            assert_eq!(staged.public.workers_placed[0], 0);
            for take in [true, false] {
                let mut resolved = staged.clone();
                resolved
                    .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take })
                    .unwrap();
                let owner = &resolved.public.players[0];
                assert_eq!(owner.supply.food, u32::from(!take));
                assert_eq!(owner.supply.grain, u32::from(take));
                assert_eq!(owner.farm[1].tile, field(None, 0));
                assert_eq!(resolved.public.workers_placed[0], 1);
                if !take {
                    game = resolved;
                }
            }
        }

        game.public.active_player = 0;
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        let sow = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        };
        assert!(matches!(
            game.apply_with_decisions(sow).unwrap(),
            Transition::Paused(_)
        ));
        game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
            .unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(owner.farm[1].tile, field(Some(Crop::Grain), 3));
    }

    #[test]
    fn c026_extra_baking_keeps_the_normal_baking_gate_and_payment() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Improvement};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::Game;

        fn work(space: Space, detail: Detail) -> Action {
            Action { space, detail }
        }

        fn do_work(game: &mut Game, space: Space) {
            assert!(matches!(
                game.apply_with_decisions(work(space, Detail::None))
                    .unwrap(),
                Transition::Completed
            ));
        }

        fn plow(game: &mut Game, space: Space) -> Transition {
            let (next, transition) = (0..crate::model::FARM_CELLS)
                .find_map(|cell| {
                    let mut next = game.clone();
                    let detail = match space {
                        Space::Farmland => Detail::Plow { cell },
                        Space::Cultivation => Detail::Cultivate {
                            plow: Some(cell),
                            plantings: vec![],
                        },
                        _ => unreachable!(),
                    };
                    let applied = next.apply_with_decisions(work(space, detail)).ok()?;
                    Some((next, applied))
                })
                .expect("a normal plow is legal");
            *game = next;
            transition
        }

        fn buy_fireplace(game: &mut Game) {
            assert!(matches!(
                game.apply_with_decisions(work(
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                ))
                .unwrap(),
                Transition::Completed
            ));
        }

        fn verify_bake_options(game: &Game, space: Space) -> Game {
            let before_food = game.public.players[0].supply.food;
            assert_eq!(game.public.players[0].supply.grain, 1);
            let mut staged = game.clone();
            let Transition::Paused(pending) = plow(&mut staged, space) else {
                panic!("C026 must offer baking after {space:?}");
            };
            assert_eq!(pending.player, 0);
            assert!(matches!(
                pending.kind,
                PendingKind::BakeBread { trigger_space, .. } if trigger_space == space
            ));
            for confirmed in [true, false] {
                let mut resolved = staged.clone();
                assert!(matches!(
                    resolved
                        .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed })
                        .unwrap(),
                    Transition::Completed
                ));
                let owner = &resolved.public.players[0];
                assert_eq!(owner.supply.grain, u32::from(!confirmed));
                assert_eq!(owner.supply.food, before_food + 2 * u32::from(confirmed));
                let restored = Game::load_json(&resolved.save_json().unwrap()).unwrap();
                assert_eq!(restored.state_hash(), resolved.state_hash());
            }
            let mut after_bake = staged;
            after_bake
                .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
                .unwrap();
            after_bake
        }

        let cards = crate::cards::card_set_for_game(2, true);
        assert!(cards.definition("C026").is_some());
        let occupations = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .take(14)
            .map(|card| card.id.clone())
            .collect::<Vec<_>>();
        let minors = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "C026")
            .take(13)
            .map(|card| card.id.clone())
            .collect::<Vec<_>>();
        let mut owner_hand = occupations[..7].to_vec();
        owner_hand.push("C026".into());
        owner_hand.extend_from_slice(&minors[..6]);
        let mut other_hand = occupations[7..].to_vec();
        other_hand.extend_from_slice(&minors[6..]);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            vec![owner_hand, other_hand],
            0,
        )
        .unwrap();
        do_work(&mut game, Space::Forest);
        do_work(&mut game, Space::DayLaborer);
        assert!(matches!(
            game.apply_with_decisions(work(
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "C026".into(),
                },
            ))
            .unwrap(),
            Transition::Completed
        ));
        do_work(&mut game, Space::Fishing);

        // The normal Farmland move is accepted even if C026 cannot offer baking.
        do_work(&mut game, Space::GrainSeeds);
        do_work(&mut game, Space::DayLaborer);
        assert!(matches!(
            plow(&mut game, Space::Farmland),
            Transition::Completed
        ));
        do_work(&mut game, Space::Forest);

        do_work(&mut game, Space::ClayPit);
        do_work(&mut game, Space::Forest);
        let bought_early = game.available_spaces().contains(&Space::MajorImprovement);
        if bought_early {
            buy_fireplace(&mut game);
        } else {
            do_work(&mut game, Space::DayLaborer);
        }
        do_work(&mut game, Space::Fishing);

        assert_eq!(game.public.round, 4);
        if bought_early {
            do_work(&mut game, Space::DayLaborer);
        } else {
            buy_fireplace(&mut game);
        }
        do_work(&mut game, Space::Forest);
        let mut baked = verify_bake_options(&game, Space::Farmland);
        do_work(&mut baked, Space::Fishing);
        assert_eq!(baked.public.round, 5);
        assert_eq!(baked.public.players[0].supply.grain, 0);
        assert!(matches!(
            plow(&mut baked, Space::Farmland),
            Transition::Completed
        ));

        let before_food = game.public.players[0].supply.food;
        let mut ordinary = game.clone();
        assert!(matches!(
            ordinary
                .apply_with_decisions(work(
                    Space::GrainUtilization,
                    Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    },
                ))
                .unwrap(),
            Transition::Completed
        ));
        assert_eq!(ordinary.public.players[0].supply.grain, 0);
        assert_eq!(ordinary.public.players[0].supply.food, before_food + 2);

        // Keep the grain in the original game and reveal Cultivation normally.
        do_work(&mut game, Space::ClayPit);
        do_work(&mut game, Space::Fishing);
        while !game.available_spaces().contains(&Space::Cultivation) {
            assert!(game.public.round < 14);
            do_work(&mut game, Space::DayLaborer);
            do_work(&mut game, Space::Forest);
            do_work(&mut game, Space::Fishing);
            do_work(&mut game, Space::ClayPit);
        }
        verify_bake_options(&game, Space::Cultivation);
    }

    #[test]
    fn c074_requires_one_occupation_and_schedules_wood_on_remaining_even_rounds() {
        let mut set = set();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let card = set.definition("C074").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 2;
        assert!(!can_play(&set, card, &p, 3, 0));

        p.played_cards.push("occ1".into());
        assert!(can_play(&set, card, &p, 3, 0));
        play_via_dispatch(&set, &mut p, "C074", CardKind::MinorImprovement, 3);
        assert_eq!(p.supply.food, 0);
        let scheduled_rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(scheduled_rounds, vec![4, 6, 8, 10, 12, 14]);
        for r in [4u8, 6, 8, 10, 12, 14] {
            let entries = &p.round_space_deliveries[&r];
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].card_id, "C074");
            assert_eq!(
                entries[0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1
                }
            );
        }

        let mut p_round2 = Player::new(0, 0);
        p_round2.supply.food = 2;
        p_round2.played_cards.push("occ1".into());
        play_via_dispatch(&set, &mut p_round2, "C074", CardKind::MinorImprovement, 2);
        assert_eq!(
            p_round2
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );

        let mut p_round14 = Player::new(0, 0);
        p_round14.supply.food = 2;
        p_round14.played_cards.push("occ1".into());
        play_via_dispatch(&set, &mut p_round14, "C074", CardKind::MinorImprovement, 14);
        assert!(p_round14.round_space_deliveries.is_empty());
    }

    #[test]
    fn c077_costs_one_food_and_schedules_clay_on_next_three_rounds() {
        let set = set();
        let card = set.definition("C077").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        play_via_dispatch(&set, &mut p, "C077", CardKind::MinorImprovement, 5);
        assert_eq!(p.supply.food, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![6, 7, 8]
        );
        for r in [6u8, 7, 8] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Clay,
                    amount: 1
                }
            );
        }

        let mut p_late = Player::new(0, 0);
        p_late.supply.food = 1;
        play_via_dispatch(&set, &mut p_late, "C077", CardKind::MinorImprovement, 13);
        assert_eq!(
            p_late
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![14]
        );
    }

    #[test]
    fn c078_costs_one_food_and_schedules_reed_at_offsets_5_7_9_11_13() {
        let set = set();
        let card = set.definition("C078").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        play_via_dispatch(&set, &mut p, "C078", CardKind::MinorImprovement, 1);
        assert_eq!(p.supply.food, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![6, 8, 10, 12, 14]
        );
        for r in [6u8, 8, 10, 12, 14] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Reed,
                    amount: 1
                }
            );
        }

        let mut p_overflow = Player::new(0, 0);
        p_overflow.supply.food = 1;
        play_via_dispatch(&set, &mut p_overflow, "C078", CardKind::MinorImprovement, 6);
        assert_eq!(
            p_overflow
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![11, 13]
        );
    }

    #[test]
    fn c079_requires_two_occupations_and_schedules_stone_on_remaining_even_rounds() {
        let mut set = set();
        for id in ["occ1", "occ2"] {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let card = set.definition("C079").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.wood = 2;
        p.played_cards.push("occ1".into());
        assert!(!can_play(&set, card, &p, 3, 0));

        p.played_cards.push("occ2".into());
        assert!(can_play(&set, card, &p, 3, 0));
        play_via_dispatch(&set, &mut p, "C079", CardKind::MinorImprovement, 3);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );
        for r in [4u8, 6, 8, 10, 12, 14] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Stone,
                    amount: 1
                }
            );
        }
    }

    #[test]
    fn c118_is_free_occupation_and_schedules_wood_on_next_five_rounds() {
        let set = set();
        let card = set.definition("C118").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        play_via_dispatch(&set, &mut p, "C118", CardKind::Occupation, 1);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![2, 3, 4, 5, 6]
        );
        for r in [2u8, 3, 4, 5, 6] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1
                }
            );
        }

        let mut p_overflow = Player::new(0, 0);
        play_via_dispatch(&set, &mut p_overflow, "C118", CardKind::Occupation, 12);
        assert_eq!(
            p_overflow
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![13, 14]
        );
    }

    #[test]
    fn c077_c078_c118_deliver_at_round_start_in_real_engine() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for id in ["C077", "C078", "C118"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == id)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "C077" | "C078" | "C118"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();

        // Round 1: seat 0 plays C118 (free 1st occupation) and C077 (1 food).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C118".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C077".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2 start: C118 grants 1 wood and C077 grants 1 clay.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&2));

        // Round 2: seat 0 plays C078 (1 food -> reed on 7, 9, 11, 13; +13=15 discarded).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C078".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&7)
            .unwrap()
            .iter()
            .any(|d| d.card_id == "C078"));
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&13)
            .unwrap()
            .iter()
            .any(|d| d.card_id == "C078"));
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&15));
    }

    #[test]
    fn c074_and_c079_collect_on_even_rounds_in_real_engine() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for id in ["C074", "C079", "C116", "C118"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == id)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "C074" | "C079" | "C116" | "C118"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();

        // Round 1: seat 0 plays C116 (free 1st occupation, +1 wood) and C074 (2 food).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C116".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C074".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2 start: C074 delivers 1 wood for even round 2 (total 2 wood).
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 2);
        assert_eq!(
            game.public.players[0]
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );

        // Round 2: seat 0 takes DayLaborer (+2 food) and plays C118 (1 food, 2nd occ;
        // C116 grants +1 wood for the food paid as that occupation's cost).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C118".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 3 start: odd round, so C118 delivers 1 wood while C074 waits.
        // Wood is 4: C116 on-play 1 + C074 at round 2 + C116's bonus for the
        // food paid to play C118 (2nd occupation) in round 2 + C118 at round 3.
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.wood, 4);

        // Round 3: seat 0 plays C079 (2 wood, 2 occupations satisfied -> stone on 4,6,8,10,12,14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C079".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.players[0].supply.wood, 2);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 4 start: even round 4 delivers 1 stone (C079) and 2 wood
        // (C074 + C118), taking wood from 2 (after C079's cost) to 4.
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.stone, 1);
        assert_eq!(game.public.players[0].supply.wood, 4);
    }

    #[test]
    fn c043_farm_building_and_c045_stew_place_food_on_future_rounds() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["C043", "C045"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| card.id != "C043" && card.id != "C045");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        // Put C043 (1 VP) and C045 (0 VP) into seat 0's played area cleanly.
        for cid in ["C043", "C045"] {
            game.cards.hands[0].retain(|id| id != cid);
            game.public.players[0].played_cards.push(cid.into());
        }
        game.public.players[0].card_points += 1;
        game.public.players[0].supply.clay = 2;
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 uses DayLaborer (+2 food immediately, C045 places 1 food on R2..=R5).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 builds Fireplace2 via MajorImprovement (C043 places 1 food on R2..=R4).
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == crate::model::RoundCard::MajorImprovement)
        {
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2 start: seat 0 collects +1 (C045) + +1 (C043) = +2 food on top of DayLaborer's +2.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
    }

    #[test]
    fn c003_reachable_through_the_default_registry() {
        let set = set();
        let def = set
            .definition("C003")
            .expect("C003 must be in verified_band_c_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::LeftNeighborHand);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasUnplacedPerson,
                },
                CardEffect::OnPlayCarriageTrip,
            ]
        );
    }

    #[test]
    fn c003_carriage_trip_work_phase_extra_placement_and_pass_left() {
        use crate::anytime_free_action_ops::{apply_carriage_trip_on_play, CarriageTripError};

        let mut unplaced = 2;
        let out = apply_carriage_trip_on_play(true, &mut unplaced, 1, 3)
            .expect("work-phase play with unplaced person should succeed");
        assert!(out.placed_extra_person);
        assert_eq!(out.remaining_unplaced_people, 1);
        assert_eq!(unplaced, 1);
        assert_eq!(out.passed_to_seat, Some(2));

        // Outside work phase: does not place extra person, still passes left (wrapping around).
        let mut outside = 1;
        let out_non_work = apply_carriage_trip_on_play(false, &mut outside, 2, 3)
            .expect("non-work-phase play with unplaced person should still pass left");
        assert!(!out_non_work.placed_extra_person);
        assert_eq!(out_non_work.remaining_unplaced_people, 1);
        assert_eq!(out_non_work.passed_to_seat, Some(0));

        // Requires at least 1 unplaced person.
        let mut none_left = 0;
        assert_eq!(
            apply_carriage_trip_on_play(true, &mut none_left, 0, 3),
            Err(CarriageTripError::NoUnplacedPerson)
        );
    }

    #[test]
    fn c139_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C139"),
            "C139 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c143_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C143"),
            "C143 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c139_basketmakers_wife_conversion_and_definition() {
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C139")
            .expect("C139 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        let mut supply = crate::model::Supply::default();
        supply.set(Good::Reed, 3);
        let gained =
            crate::anytime_free_action_ops::apply_basketmakers_wife_conversion(&mut supply, 2)
                .unwrap();
        assert_eq!(gained, 4);
        assert_eq!(supply.get(Good::Reed), 1);
        assert_eq!(supply.get(Good::Food), 4);
        assert!(
            crate::anytime_free_action_ops::apply_basketmakers_wife_conversion(&mut supply, 2)
                .is_err()
        );
    }

    #[test]
    fn c143_stone_buyer_definition_and_round_purchase() {
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C143")
            .expect("C143 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayExchangeGain {
                give: Good::Food,
                give_amount: 1,
                receive: Good::Stone,
                receive_amount: 2,
            }
        )));
        let mut supply = crate::model::Supply::default();
        supply.set(Good::Food, 3);
        crate::anytime_free_action_ops::apply_stone_buyer_round_purchase(&mut supply).unwrap();
        assert_eq!(supply.get(Good::Food), 1);
        assert_eq!(supply.get(Good::Stone), 1);
        assert!(
            crate::anytime_free_action_ops::apply_stone_buyer_round_purchase(&mut supply).is_err()
        );
    }

    #[test]
    fn c082_general_store_offers_optional_multi_exchange_after_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let c082 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C082")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = c082;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C082")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["C082".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .expect("playing C082 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 uses Day Laborer (gains 2 food -> total 4 food) and triggers C082 pending decision
        game.apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("DayLaborer pauses for C082 optional exchange");
        assert!(game.pending.is_some());
        let pending = game.pending.clone().unwrap();
        crate::card_events::apply_after_worker_optional_decision(
            &pending,
            &mut game.public.players[0],
            &mut game.delayed_well,
            &mut game.public.well_food_schedule,
            None,
            game.public.round,
            true,
        )
        .expect("confirming C082 succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
    }

    #[test]
    fn c040_canvas_sack_requires_zero_played_occupations() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C040" || c.id == "C109"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C040")
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C109")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = vec!["C040".to_owned(), "C109".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = minors.iter().skip(6).take(7).cloned().collect::<Vec<_>>();
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C109".into(),
            },
        })
        .expect("playing C109 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("player 1 turn succeeds");
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: 0,
                },
            })
            .expect_err("C040 must refuse play once an occupation is played");
        assert!(
            err.contains("prerequisites are unmet"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn c040_canvas_sack_requires_explicit_affordable_payment() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let def = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C040")
            .unwrap();
        set.definitions.push(def);
        set.definitions.sort_by_key(|card| card.id != "C040");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        // Plain PlayMinor is refused: the one_of payment must ride
        // PlayMinorChoice so the choice is explicit action data.
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C040".into(),
                },
            })
            .expect_err("plain PlayMinor must be rejected for a choice card");
        assert!(err.contains("requires a choice"), "unexpected error: {err}");
        // With neither 1 grain nor 1 reed in stock, play legality rejects
        // before any state changes (the empty `cost` vec alone must not make
        // the card free — review finding on PR #1691).
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: 0,
                },
            })
            .expect_err("C040 must not be playable without grain or reed");
        assert!(
            err.contains("cannot pay alternative card cost"),
            "unexpected error: {err}"
        );
        let c040_in_played = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C040");
        assert!(
            !c040_in_played,
            "a rejected play must not move C040 into the played area"
        );
    }

    #[test]
    fn c109_schnapps_distiller_definition_and_feeding_exchange() {
        let set = set();
        let def = set.definition("C109").expect("C109 missing from band_c");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Vegetable, 1)]
                    && options[0].receive_food == 5
        )));
    }

    /// C034 ナピアグラス培養機 (Elephantgrass Plant): shape per
    /// data/bga-card-specs/C034.json — minor improvement, 2 clay + 1 stone,
    /// 0 printed points, prerequisite 2 occupations, one optional
    /// reed-1 -> 1 bonus point exchange after each harvest.
    #[test]
    fn c034_definition_matches_the_printed_cost_points_and_prerequisite() {
        let set = set();
        let def = set.definition("C034").expect("C034 missing from band_c");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Clay, 2), (Good::Stone, 1)]);
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));
        assert!(def.effects.iter().any(|e| matches!(e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Reed, 1)]
                    && !options[0].take_field_grain
                    && options[0].receive_food == 0
                    && options[0].receive_points == 1
                    && !options[0].receive_animal
        )));
    }

    /// Spec case C034-legal-play: playable with two played occupations and
    /// the full cost, and unplayable without either.
    #[test]
    fn c034_requires_two_occupations_and_the_full_cost() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "occ1".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ2".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ]);
        let card = set.definition("C034").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.supply.stone = 1;
        // No occupation played yet.
        assert!(!can_play(&set, card, &p, 1, 0));
        // One occupation is still short of the printed two.
        p.played_cards.push("occ1".into());
        assert!(!can_play(&set, card, &p, 1, 0));
        // Two occupations and the full cost.
        p.played_cards.push("occ2".into());
        assert!(can_play(&set, card, &p, 1, 0));
        // Missing the stone half of the cost.
        p.supply.stone = 0;
        assert!(!can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn c126_excavator_grants_wood_clay_and_optional_stone_after_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C126"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C126")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("C126".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C126".into(),
            },
        })
        .expect("playing C126 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();

        // Day Laborer triggers C126's optional 1 food -> 1 stone exchange interrupt.
        let err = game
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect_err("Day Laborer with C126 pauses for optional stone exchange");
        assert!(
            err.contains("pending decision"),
            "unexpected error from C126 Day Laborer: {err}"
        );

        // The deterministic policy is not the human API. It must log a
        // real refusal, preserve both mandatory gains, and remain replayable.
        use crate::pending::{PendingKind, PendingResolution};
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let before = game.public.players[0].supply.clone();
        let mut cpu = game.clone();
        crate::policy::apply_policy_action(
            &mut cpu,
            action.clone(),
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("headless Day Laborer completes");
        let stock = &cpu.public.players[0].supply;
        assert_eq!(stock.wood, before.wood + 1);
        assert_eq!(stock.clay, before.clay + 1);
        assert_eq!(stock.food, before.food + 2);
        assert_eq!(stock.stone, before.stone);
        game.apply_with_decisions(action).unwrap();
        assert!(
            matches!(game.pending().map(|d| &d.kind), Some(PendingKind::ChooseTriggerOrder { triggers, .. }) if triggers.len() == 3)
        );
        game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1, 2],
        })
        .unwrap();
        assert!(
            matches!(game.pending().map(|d| &d.kind), Some(PendingKind::Custom {source_card, payload}) if source_card == "C126" && payload["card"] == "C126")
        );
        let paused = game.save_json().unwrap();
        for confirmed in [false, true] {
            let mut manual = Game::load_json(&paused).unwrap();
            manual
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":confirmed}),
                })
                .unwrap();
            let after = &manual.public.players[0].supply;
            assert_eq!(after.food, stock.food - u32::from(confirmed));
            assert_eq!(after.stone, stock.stone + u32::from(confirmed));
            assert_eq!((after.wood, after.clay), (stock.wood, stock.clay));
            let save = manual.save_json().unwrap();
            assert_eq!(
                Game::load_json(&save).unwrap().state_hash(),
                manual.state_hash()
            );
            if !confirmed {
                assert!(save == cpu.save_json().unwrap());
            }
        }
    }

    // Spec contract C126-normal / printed text (ledger card_text): the
    // occupation itself has no cost, no prerequisites, no immediate play
    // gain, and no use limit; every owner use of Day Laborer afterwards
    // adds 1 wood + 1 clay and offers the optional 1 food -> 1 stone buy.
    #[test]
    fn c126_printed_definition_matches_card_text() {
        let set = set();
        let card = set.definition("C126").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.use_limit.is_none());
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::DayLaborer,
                    give: Good::Food,
                    give_amount: 1,
                    receive: Good::Stone,
                    receive_amount: 1,
                },
            ]
        );
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    // Trigger-scope check: C126 fires only when the OWNER uses Day Laborer
    // ("アクションスペース「日雇い労働者」を使用するたび" — the card owner is
    // the user). An opponent's use grants the owner nothing and must not
    // offer the optional stone purchase either.
    #[test]
    fn c126_does_not_trigger_when_another_player_uses_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C126"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C126")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("C126".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        // Seat 0 (start player) plays C126 as its first action.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C126".into(),
            },
        })
        .expect("playing C126 succeeds");
        let (wood0, clay0, food0) = {
            let owner = &game.public.players[0].supply;
            (owner.wood, owner.clay, owner.food)
        };

        // Seat 1 then uses Day Laborer. The card owner did not use the
        // space, so neither the mandatory gains nor the purchase fire.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent Day Laborer completes without a C126 pause");
        assert!(
            game.pending.is_none(),
            "an opponent's Day Laborer use must not offer C126's exchange"
        );
        let owner = &game.public.players[0].supply;
        assert_eq!(owner.wood, wood0, "owner wood must not change");
        assert_eq!(owner.clay, clay0, "owner clay must not change");
        assert_eq!(owner.food, food0, "owner food must not change");
    }

    #[test]
    fn c029_beer_table_requires_no_grain_and_grants_bonus_plus_other_players_food() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let c029 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C029")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = c029;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C029")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["C029".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 2);
        // Prerequisite fails when player holds 1 grain
        game.public.players[0].supply.set(Good::Grain, 1);
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C029".into(),
                },
            })
            .is_err());
        // With 0 grain, C029 plays cleanly
        game.public.players[0].supply.set(Good::Grain, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C029".into(),
            },
        })
        .expect("playing C029 with 0 grain succeeds");
    }

    #[test]
    fn c039_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C039"),
            "C039 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c039_studio_boat_traveling_players_bonus_and_virtual_space() {
        use crate::anytime_free_action_ops::StudioBoatSpaceState;
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C039")
            .expect("C039 must exist");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerBonusPoints {
                space: Some(Space::TravelingPlayers),
                amount: 1,
            }
        )));

        let mut space = StudioBoatSpaceState::default();
        space.replenish(2);
        space.replenish(3);
        assert_eq!(space.accumulated_food, 2);
        let mut supply = crate::model::Supply::default();
        let (food, bp) = space.use_space(2, &mut supply).unwrap();
        assert_eq!((food, bp), (2, 1));
        assert_eq!(supply.get(Good::Food), 2);
        assert_eq!(space.accumulated_food, 0);
        // 4-player games do not activate the virtual space.
        space.replenish(4);
        assert_eq!(space.accumulated_food, 0);
        assert!(space.use_space(4, &mut supply).is_err());
    }

    #[test]
    fn c040_canvas_sack_on_play_grain_and_reed_paths() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        for (pay_reed, expected_wood, expected_veg) in [(false, 0u32, 1u32), (true, 4u32, 0u32)] {
            let mut set = verified_basic_card_set(2).unwrap();
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == "C040")
                .unwrap();
            set.definitions.push(def);
            set.definitions.sort_by_key(|card| card.id != "C040");
            let mut hands = vec![Vec::new(); 2];
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
                for hand in &mut hands {
                    hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
                }
            }
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed: 0,
                    additional_action_space_enabled: false,
                },
                set,
                hands,
                0,
            )
            .unwrap();
            if pay_reed {
                game.public.players[0].supply.reed = 1;
            } else {
                game.public.players[0].supply.grain = 1;
            }
            // PlayMinorChoice carries the payment decision: option 0 pays the
            // 1 grain -> 1 vegetable path, option 1 pays 1 reed -> 4 wood.
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: if pay_reed { 1 } else { 0 },
                },
            })
            .unwrap();
            assert_eq!(game.public.players[0].supply.wood, expected_wood);
            assert_eq!(game.public.players[0].supply.vegetable, expected_veg);
            if pay_reed {
                assert_eq!(
                    game.public.players[0].supply.reed, 0,
                    "the chosen reed payment must be deducted"
                );
            } else {
                assert_eq!(
                    game.public.players[0].supply.grain, 0,
                    "the chosen grain payment must be deducted"
                );
            }
        }
    }

    #[test]
    fn c124_stone_importer_offers_breeding_phase_stone_buy_by_harvest_cost() {
        use crate::engine::{Action, Detail};
        use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let c124 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C124")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = c124;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["C124".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "C124")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 124,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 4;
        for _ in 0..3 {
            let sp = game.hidden_round_deck.remove(0);
            game.public.revealed.push(sp);
        }
        for p in &mut game.public.players {
            p.supply.set(Good::Food, 10);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .expect("playing C124 succeeds");
        for sp in [Space::Forest, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("final action pauses in harvest breeding phase for C124");
        assert!(game.pending.is_some());
        let food_before = game.public.players[0].supply.get(Good::Food);
        let stone_before = game.public.players[0].supply.get(Good::Stone);
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: None,
            sites: vec![],
        })
        .expect("accepting C124 in 1st harvest buys 2 stone for 2 food");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 2
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            stone_before + 2
        );
    }

    /// C124 石材輸入業者 must not open its breeding-phase buy window during a
    /// harvest whose breeding phase the owner skips with C108 居候: the
    /// printed C124 condition is the breeding phase of the 1st-6th harvest,
    /// and a C108-skipped harvest has no breeding phase for that player.
    ///
    /// The skip flag is armed directly here; the play-path arming of C108 is
    /// covered by `tests/t_62a1e802_field_crop_batch3.rs`. The scenario is
    /// otherwise the same as `c124_stone_importer_offers_breeding_phase_stone_buy_by_harvest_cost`
    /// (which pauses on the offer when the skip is not armed).
    #[test]
    fn c124_stone_importer_offer_suppressed_during_c108_skipped_harvest() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let c124 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C124")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = c124;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["C124".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "C124")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 124,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.start_player = 0;
        game.public.active_player = 0;
        // C108 居候's on-play effect (skip the owner's next harvest) without
        // spending actions on the second occupation.
        game.public.players[0].c108_next_harvest_skip.arm();
        game.public.round = 4;
        for _ in 0..3 {
            let sp = game.hidden_round_deck.remove(0);
            game.public.revealed.push(sp);
        }
        for p in &mut game.public.players {
            p.supply.set(Good::Food, 10);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .expect("playing C124 succeeds");
        for sp in [Space::Forest, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("harvest completes without a C124 breeding offer");

        assert!(
            game.pending.is_none(),
            "C108 skips the owner's breeding phase, so C124 must not open a buy window"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            0,
            "no stone may be bought during a skipped harvest"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            10,
            "C108 skips feeding and no C124 payment may be taken"
        );
        assert!(
            !game.public.players[0].c108_next_harvest_skip.armed,
            "the skip must be consumed by the round-4 harvest"
        );
    }

    // ------------------------------------------------------------------
    // C024 小麦畑のベッド (Bed in the Grain Field), Issue #2200. The main
    // scenario inherits the setup of the old PR #1147 test
    // `c024_bed_in_the_grain_field_prereq_and_next_harvest_only_family_growth`:
    // a sown grain field satisfies the prerequisite, a third room tile
    // gives the newborn space, and `Game::harvest` runs the round-4 (then
    // a second) harvest directly.
    // ------------------------------------------------------------------

    /// Round-1 game (full game card set) with seven occupations and seven
    /// minor improvements per seat and C024 dealt only into seat 0's hand
    /// (mirrors the `c105_test_hands` fixture above).
    fn c024_game(seed: u64) -> crate::model::Game {
        use crate::model::{Config, Game};

        let set = card_set_for_game(2, true);
        assert!(set.definition("C024").is_some(), "C024 must be defined");
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
        hands[0].push("C024".to_owned());
        let mut occupations = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone());
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "C024")
            .map(|card| card.id.clone());
        for hand in hands.iter_mut() {
            for _ in 0..7 {
                hand.push(occupations.next().expect("enough occupations"));
            }
            for _ in 0..7 {
                hand.push(minors.next().expect("enough minors"));
            }
        }
        // Seat 0 already holds C024 (one of its 7 minor improvements), so
        // drop the extra minor dealt above to keep the hand at 7 cards:
        // remove the last non-C024 card.
        let extra = hands[0]
            .iter()
            .rposition(|id| id != "C024")
            .expect("seat 0 dealt a non-C024 card");
        hands[0].remove(extra);
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C024 test game setup is valid")
    }

    fn c024_breeding_plan() -> crate::breeding::BreedingPlan {
        crate::breeding::BreedingPlan {
            births: Vec::new(),
            before_birth: None,
            e090_plows: 0,
        }
    }

    /// Run `Game::harvest` with default (decline-all-optional) plans.
    fn c024_run_harvest(game: &mut crate::model::Game) {
        let feeding = vec![crate::harvest::FeedingPlan::default(); 2];
        let breeding = vec![c024_breeding_plan(); 2];
        game.harvest(&feeding, &breeding)
            .expect("C024 harvest succeeds");
        assert!(game.pending.is_none(), "C024 harvest must not pause");
    }

    /// Play C024 from seat 0's hand through the Meeting Place.
    fn c024_play(game: &mut crate::model::Game) {
        use crate::engine::{Action, Detail};

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C024".to_owned(),
            },
        })
        .expect("C024 plays with 1 grain field");
        assert!(
            game.public.players[0].c024_next_harvest_family_growth,
            "playing C024 arms the one-shot next-harvest growth"
        );
        assert_eq!(
            game.public.players[0].family, 2,
            "no growth happens at play time"
        );
    }

    #[test]
    fn c024_definition_matches_spec_fields() {
        let band_set = set();
        let def = band_set.definition("C024").expect("C024 must be defined");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert!(def.cost.is_empty(), "C024 has no printed cost");
        assert_eq!(def.points, 0, "C024 has 0 printed points");
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, crate::cards::PostPlayDestination::PlayedArea);
        assert!(
            def.effects.contains(&CardEffect::Prerequisite {
                rule: CardRequirement::MinimumCropFields {
                    crop: Crop::Grain,
                    number: 1,
                },
            }),
            "C024 prerequisite is 1 grain field"
        );
        assert!(
            def.effects
                .contains(&CardEffect::NextHarvestFamilyGrowthWithRoom),
            "C024 arms the next-harvest family growth"
        );
    }

    /// Inherited from old PR #1147: the grain-field prerequisite gates
    /// play; with a newborn's room the first harvest grows the family
    /// exactly once (the newborn eats in that harvest), and a later
    /// harvest does not grow again.
    #[test]
    fn c024_bed_in_the_grain_field_prereq_and_next_harvest_only_family_growth() {
        // Prerequisite: 1 grain field.
        let band_set = set();
        let def = band_set.definition("C024").unwrap();
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&band_set, def, &p, 1, 0),
            "C024 cannot be played without a grain field"
        );
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert!(
            can_play(&band_set, def, &p, 1, 0),
            "C024 can be played with 1 grain field"
        );

        // Room for a newborn: a third room tile (3 rooms, 2 family).
        let mut game = c024_game(602);
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // Start rooms are cells 0 and 5; the third room goes adjacent to
        // cell 5 (cell 6) so the rooms stay connected (farm invariants).
        game.public.players[0].farm[6].tile = Tile::Room;
        c024_play(&mut game);

        // First harvest: growth at harvest start, before fields/feeding —
        // 2 adults (4 food) + 1 newborn (1 food) = 5 food owed.
        game.public.round = 4;
        for player in &mut game.public.players {
            player.supply.set(Good::Food, 10);
        }
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3, "the next harvest grows the family by 1");
        assert_eq!(
            owner.newborns, 1,
            "the C024 child is this harvest's newborn"
        );
        assert_eq!(owner.supply.get(Good::Food), 5);
        assert_eq!(
            owner.supply.get(Good::Grain),
            1,
            "the grain field still yields in the same field phase"
        );
        assert!(
            !owner.c024_next_harvest_family_growth,
            "the one-shot flag is consumed at the first harvest"
        );

        // Second harvest (a fourth room is available): no second growth.
        game.public.players[0].farm[7].tile = Tile::Room;
        game.public.players[0].newborns = 0;
        game.public.players[0].supply.set(Good::Food, 10);
        game.public.players[1].supply.set(Good::Food, 10);
        game.public.round = 7;
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3, "C024 must not trigger again");
        assert_eq!(owner.newborns, 0);
        assert_eq!(owner.supply.get(Good::Food), 4, "3 adults owe 6 food");
    }

    /// No room for the newborn at the next harvest: no growth, and the
    /// flag is still consumed (building a room later does not defer the
    /// effect to a following harvest).
    #[test]
    fn c024_no_room_at_next_harvest_consumes_without_growth_or_deferral() {
        let mut game = c024_game(603);
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // Default farm: 2 rooms for a family of 2 — no newborn space.
        c024_play(&mut game);

        game.public.round = 4;
        for player in &mut game.public.players {
            player.supply.set(Good::Food, 10);
        }
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 2, "no room, no growth");
        assert_eq!(owner.supply.get(Good::Food), 6, "2 adults owe 4 food");
        assert!(
            !owner.c024_next_harvest_family_growth,
            "the flag is consumed even without a room"
        );

        // A third room before the following harvest must not resurrect it.
        game.public.players[0].farm[6].tile = Tile::Room;
        game.public.players[0].supply.set(Good::Food, 10);
        game.public.players[1].supply.set(Good::Food, 10);
        game.public.round = 7;
        c024_run_harvest(&mut game);
        assert_eq!(
            game.public.players[0].family, 2,
            "consumed C024 never defers to a later harvest"
        );
    }

    /// C024 played during round 14's work phase triggers at round 14's
    /// harvest start (the next harvest on or after the play round).
    #[test]
    fn c024_played_in_round_14_triggers_at_that_rounds_harvest() {
        let mut game = c024_game(604);
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[0].farm[6].tile = Tile::Room;
        while game.public.round < 14 {
            game.start_round().expect("advance to round 14");
        }
        game.public.active_player = 0;
        c024_play(&mut game);

        for player in &mut game.public.players {
            player.supply.set(Good::Food, 10);
        }
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3, "round-14 play grows at round-14 harvest");
        assert_eq!(owner.supply.get(Good::Food), 5);
        assert!(!owner.c024_next_harvest_family_growth);
    }

    /// C108 overlap (decided for Issue #2200): a C108-skipped harvest is
    /// skipped entirely for the owner, so C024 does not grow there; its
    /// flag is consumed at that harvest start (no deferral), while C108's
    /// own skip consumption is unchanged.
    #[test]
    fn c024_under_c108_skipped_harvest_is_consumed_without_growth() {
        let mut game = c024_game(605);
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        game.public.players[0].farm[6].tile = Tile::Room;
        c024_play(&mut game);
        // C108's on-play arming without spending a second action; the
        // C108 play path itself is covered by its own tests.
        game.public.players[0].c108_next_harvest_skip.arm();

        game.public.round = 4;
        for player in &mut game.public.players {
            player.supply.set(Good::Food, 10);
        }
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 2, "a skipped harvest grows no newborn");
        assert_eq!(
            owner.supply.get(Good::Food),
            10,
            "C108 still skips the owner's feeding phase"
        );
        assert!(
            !owner.c024_next_harvest_family_growth,
            "C024 is consumed at the skipped harvest start"
        );
        assert!(
            !owner.c108_next_harvest_skip.armed,
            "C108's skip is consumed as before"
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            6,
            "the other player's harvest resolves normally"
        );

        // The following harvest is not skipped, but C024 does not defer:
        // a room is available, yet the family does not grow.
        for player in &mut game.public.players {
            player.supply.set(Good::Food, 10);
        }
        game.public.round = 7;
        c024_run_harvest(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 2, "consumed C024 never defers past C108");
        assert_eq!(owner.supply.get(Good::Food), 6);
    }

    /// C073 海藻肥料: dispatch one Sow through the shared after-sow
    /// dispatcher at `round` and return the owner.
    fn c073_after_sow(
        round: u8,
        unconditional: bool,
        plantings: &[(usize, crate::model::Crop)],
    ) -> Player {
        let set = set();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("C073".into());
        let plants: Vec<crate::engine::Plant> = plantings
            .iter()
            .map(|&(cell, crop)| crate::engine::Plant {
                cell,
                crop,
                extra: false,
            })
            .collect();
        let payload = crate::sow_hooks::SowPayload::from_plantings(
            &players[0],
            Some(Space::GrainUtilization),
            unconditional,
            &plants,
            &[],
        );
        let mut cards = crate::cards::CardState::default();
        let mut accumulations = std::collections::BTreeMap::new();
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let mut uses_game = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_after_sow_with_payload(
            &set,
            0,
            Some(&payload),
            &mut cards,
            &mut players,
            &mut accumulations,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert!(pending.is_none(), "unconditional gains never pause");
        players.into_iter().next().unwrap()
    }

    /// C073-normal: before round 11 each unconditional Sow grants 1 grain
    /// regardless of the crop sown (spec `C073-normal`).
    #[test]
    fn c073_gains_grain_per_unconditional_sow_before_round_11() {
        let card = set().definition("C073").unwrap().clone();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        assert_eq!(card.points, 0);
        let p = c073_after_sow(
            5,
            true,
            &[
                (1, crate::model::Crop::Grain),
                (2, crate::model::Crop::Vegetable),
            ],
        );
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 0);
        let boundary = c073_after_sow(10, true, &[(1, crate::model::Crop::Grain)]);
        assert_eq!(boundary.supply.grain, 1, "round 10 still grants grain");
        assert_eq!(boundary.supply.vegetable, 0);
    }

    /// C073-round11: from round 11 the gain is 1 vegetable instead of
    /// grain (spec `C073-round11`).
    #[test]
    fn c073_gains_vegetable_instead_from_round_11() {
        let p = c073_after_sow(11, true, &[(1, crate::model::Crop::Grain)]);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.supply.grain, 0);
        let late = c073_after_sow(14, true, &[(1, crate::model::Crop::Vegetable)]);
        assert_eq!(late.supply.vegetable, 1);
    }

    /// C073-not-triggered: a restricted card-granted Sow never grants,
    /// even from round 11 (spec `C073-not-triggered`).
    #[test]
    fn c073_not_triggered_by_restricted_sow() {
        let p = c073_after_sow(12, false, &[(1, crate::model::Crop::Vegetable)]);
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);
    }

    // ------------------------------------------------------------------
    // C105 かご運び (Basket Carrier)
    // ------------------------------------------------------------------

    /// Seven occupations and seven minor improvements per seat, with C105
    /// dealt only into seat 0's hand.
    fn c105_test_hands(set: &CardSet, players: usize) -> Vec<Vec<String>> {
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
        hands[0].push("C105".to_owned());
        let mut occupations = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "C105")
            .map(|card| card.id.clone());
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone());
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take_occ = if seat == 0 { 6 } else { 7 };
            for _ in 0..take_occ {
                let next = occupations.next().expect("enough occupations");
                hand.push(next);
            }
            for _ in 0..7 {
                let next = minors.next().expect("enough minors");
                hand.push(next);
            }
        }
        hands
    }

    /// Round-4 game with C105 either played by seat 0 (moved from its hand
    /// into `played_cards` so the location partition stays exact) or left in
    /// seat 0's hand. Seat 0 starts harvest with `food0` food and 0 wood,
    /// reed, and grain; family is 2 with 0 newborns (4 food feeding cost).
    fn c105_harvest_game(c105_played: bool, food0: u32) -> crate::model::Game {
        use crate::model::{Config, Game};
        let set = card_set_for_game(2, true);
        assert!(set.definition("C105").is_some());
        let hands = c105_test_hands(&set, 2);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C105 test game setup is valid");
        if c105_played {
            game.cards.hands[0].retain(|id| id != "C105");
            game.public.players[0].played_cards.push("C105".to_owned());
        }
        game.public.round = 4;
        for (index, player) in game.public.players.iter_mut().enumerate() {
            player.supply.food = if index == 0 { food0 } else { 30 };
            player.supply.wood = 0;
            player.supply.reed = 0;
            player.supply.grain = 0;
        }
        game
    }

    fn c105_breeding_plan() -> crate::breeding::BreedingPlan {
        crate::breeding::BreedingPlan {
            births: Vec::new(),
            before_birth: None,
            e090_plows: 0,
        }
    }

    /// Run main's harvest (`Game::harvest`) with the given per-seat
    /// `c105_basket_carrier_purchase` flags on a harvest-round game,
    /// declining every unrelated optional exchange.
    fn c105_run_harvest_flags(game: &mut crate::model::Game, flags: [bool; 2]) {
        let mut feeding = vec![crate::harvest::FeedingPlan::default(); 2];
        for (index, plan) in feeding.iter_mut().enumerate() {
            plan.c105_basket_carrier_purchase = flags[index];
        }
        let breeding = vec![c105_breeding_plan(); 2];
        game.harvest(&feeding, &breeding)
            .expect("harvest with C105 plan flag succeeds");
        assert!(game.pending.is_none(), "C105 does not pause harvest");
    }

    /// Final worker placement of round 4 executed through `apply_with_plans`
    /// so the full engine harvest cycle runs (`prepare_pre_harvest`, harvest,
    /// post-harvest round-end, `start_round` into round 5).
    fn c105_run_last_worker_placement(
        game: &mut crate::model::Game,
        space: crate::model::Space,
        buy_flag: bool,
    ) {
        use crate::engine::{Action, Detail};
        let mut feeding = vec![crate::harvest::FeedingPlan::default(); 2];
        feeding[0].c105_basket_carrier_purchase = buy_flag;
        game.apply_with_plans(
            Action {
                space,
                detail: Detail::None,
            },
            Some(feeding),
            Some(vec![c105_breeding_plan(); 2]),
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("round 4 final worker placement with C105 plan succeeds");
    }

    fn c105_supply_of(game: &crate::model::Game, seat: usize) -> (u32, u32, u32, u32) {
        let s = &game.public.players[seat].supply;
        (s.food, s.wood, s.reed, s.grain)
    }

    fn c105_deltas(a: &crate::model::Game, b: &crate::model::Game) -> (i64, i64, i64, i64) {
        let (fa, wa, ra, ga) = c105_supply_of(a, 0);
        let (fb, wb, rb, gb) = c105_supply_of(b, 0);
        let d0 = i64::from(fa) - i64::from(fb);
        let d1 = i64::from(wa) - i64::from(wb);
        let d2 = i64::from(ra) - i64::from(rb);
        let d3 = i64::from(ga) - i64::from(gb);
        (d0, d1, d2, d3)
    }

    #[test]
    fn c105_definition_matches_spec_fields() {
        let found: Vec<CardDefinition> = verified_band_c_cards()
            .into_iter()
            .filter(|card| card.id == "C105")
            .collect();
        assert_eq!(found.len(), 1, "C105 defined once in verified_band_c_cards");
        let def = &found[0];
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty(), "C105 has no occupation cost");
        assert_eq!(def.points, 0, "C105 has 0 printed points");
        assert!(def.use_limit.is_none());
        let expected_dest = crate::cards::PostPlayDestination::PlayedArea;
        assert_eq!(def.post_play, expected_dest);
        let expected_effects = vec![CardEffect::HarvestStartBasketCarrierPurchase {
            food_cost: 2,
            receive_goods: vec![(Good::Wood, 1), (Good::Reed, 1), (Good::Grain, 1)],
        }];
        assert_eq!(def.effects, expected_effects);
        let basic_set = verified_basic_card_set(2).expect("basic set");
        assert!(basic_set.definition("C105").is_none());
    }

    #[test]
    fn c105_eligible_in_default_game_pool_for_two_three_four_players() {
        // Ledger `eligible_2`, `eligible_3`, and `eligible_4` are all `yes`
        // (spec `bga.eligibility`: 2/3/4 = yes), so C105 is dealt in all pools.
        for players in [2usize, 3, 4] {
            let set = card_set_for_game(players, true);
            let msg = format!("C105 in default game pool at {players} players");
            let def = set.definition("C105").expect(&msg);
            assert_eq!(def.kind, CardKind::Occupation);
        }
    }

    #[test]
    fn c105_play_at_lessons_moves_to_played_area_and_has_no_on_play_gain() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let set = card_set_for_game(2, true);
        let hands = c105_test_hands(&set, 2);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C105 two-player setup is valid");
        assert_eq!(game.public.round, 1);
        assert!(game.cards.hands[0].iter().any(|id| id == "C105"));
        let supply_before = game.public.players[0].supply.clone();

        // First occupation played at Lessons: fee 0, C105 cost is empty.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C105".to_owned(),
            },
        })
        .expect("playing free C105 at Lessons succeeds");

        assert!(game.pending.is_none(), "C105 has no on-play decision");
        assert_eq!(game.public.round, 1);
        let still_in_hand = game.cards.hands[0].iter().any(|id| id == "C105");
        assert!(!still_in_hand, "C105 leaves the hand on play");
        let p0_played = &game.public.players[0].played_cards;
        assert!(p0_played.iter().any(|id| id == "C105"));
        assert_eq!(game.public.players[0].supply, supply_before);
    }

    /// Contract `C105-normal` (scope effect_only): at harvest start, paying
    /// 2 food grants 1 wood, 1 reed, and 1 grain (`food_delta: -2`, each
    /// goods delta `+1`). Both arms also pay the ordinary 4 stored food for
    /// a family of 2 later in feeding (`10 -> 4` after paying 2 to C105,
    /// `10 -> 6` when declining), leaving feeding fully paid from food.
    #[test]
    fn c105_harvest_start_normal_purchase_matches_contract_deltas() {
        let mut buy_game = c105_harvest_game(true, 10);
        let mut decline_game = buy_game.clone();

        c105_run_harvest_flags(&mut buy_game, [true, false]);
        c105_run_harvest_flags(&mut decline_game, [false, false]);

        assert_eq!(c105_supply_of(&buy_game, 0), (4, 1, 1, 1));
        assert_eq!(buy_game.public.players[0].begging, 0);
        assert_eq!(c105_supply_of(&decline_game, 0), (6, 0, 0, 0));
        assert_eq!(decline_game.public.players[0].begging, 0);
        assert_eq!(c105_deltas(&buy_game, &decline_game), (-2, 1, 1, 1));

        // `decision_owner: owner`: another player gets nothing from C105.
        let buy_p1_supply = &buy_game.public.players[1].supply;
        let decline_p1_supply = &decline_game.public.players[1].supply;
        assert_eq!(buy_p1_supply, decline_p1_supply);
        assert_eq!(c105_supply_of(&buy_game, 1).1, 0);
        assert_eq!(c105_supply_of(&buy_game, 1).2, 0);
        assert_eq!(c105_supply_of(&buy_game, 1).3, 0);
    }

    #[test]
    fn c105_harvest_start_declined_makes_no_purchase() {
        let mut game = c105_harvest_game(true, 10);
        c105_run_harvest_flags(&mut game, [false, false]);
        assert_eq!(c105_supply_of(&game, 0), (6, 0, 0, 0));
    }

    #[test]
    fn c105_harvest_start_requires_played_c105_and_owner_plan_flag() {
        // Flag set for seat 0 while C105 is only in seat 0's hand (unplayed).
        let mut in_hand = c105_harvest_game(false, 10);
        assert!(in_hand.public.players[0].played_cards.is_empty());
        assert!(in_hand.cards.hands[0].iter().any(|id| id == "C105"));
        c105_run_harvest_flags(&mut in_hand, [true, false]);
        assert_eq!(c105_supply_of(&in_hand, 0), (6, 0, 0, 0));

        // Flag set for seat 1 which does NOT own C105, while the C105 owner
        // (seat 0) declines (`flags = [false, true]`).
        let mut non_owner_flag = c105_harvest_game(true, 10);
        c105_run_harvest_flags(&mut non_owner_flag, [false, true]);
        assert_eq!(c105_supply_of(&non_owner_flag, 0), (6, 0, 0, 0));
        assert_eq!(c105_supply_of(&non_owner_flag, 1), (26, 0, 0, 0));
    }

    /// Contract `C105-edge` (scope effect_only): with only 1 food (`< 2`) at
    /// harvest start, `effect_allowed` is false — the exchange does not run
    /// (`food_delta: 0`, goods deltas `0`) and best-effort handling never
    /// returns an error or takes partial payment.
    #[test]
    fn c105_harvest_start_insufficient_food_matches_edge_contract() {
        let mut edge_game = c105_harvest_game(true, 1);
        let mut baseline_game = edge_game.clone();

        c105_run_harvest_flags(&mut edge_game, [true, false]);
        c105_run_harvest_flags(&mut baseline_game, [false, false]);

        let edge = &edge_game.public.players[0];
        let baseline = &baseline_game.public.players[0];
        assert_eq!(edge.supply, baseline.supply);
        assert_eq!(edge.begging, baseline.begging);
        assert_eq!(c105_supply_of(&edge_game, 0), (0, 0, 0, 0));
        assert_eq!(c105_deltas(&edge_game, &baseline_game), (0, 0, 0, 0));
    }

    #[test]
    fn c105_harvest_start_is_once_per_harvest_and_optional_each_harvest() {
        let mut game = c105_harvest_game(true, 30);

        // Harvest round 4: fires once (exactly 1 wood/reed/grain, not doubled).
        c105_run_harvest_flags(&mut game, [true, false]);
        assert_eq!(c105_supply_of(&game, 0), (24, 1, 1, 1));

        // Next harvest (round 7): can buy again.
        game.public.round = 7;
        c105_run_harvest_flags(&mut game, [true, false]);
        assert_eq!(c105_supply_of(&game, 0), (18, 2, 2, 2));

        // Harvest round 9: owner declines again; nothing is taken.
        game.public.round = 9;
        c105_run_harvest_flags(&mut game, [false, false]);
        assert_eq!(c105_supply_of(&game, 0), (14, 2, 2, 2));
    }

    /// Full engine path: play C105 at Lessons in round 1 via `Game::apply`,
    /// place all workers through rounds 1–4 via `Game::apply`, and pass our
    /// `FeedingPlan` choices to `apply_with_plans` on the final placement of
    /// harvest round 4. Only the C105 flag differs between the two clones.
    #[test]
    fn c105_harvest_purchase_runs_inside_engine_round_cycle() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        const SAFE_SPACES: [Space; 4] = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::Forest,
        ];

        let set = card_set_for_game(2, true);
        let hands = c105_test_hands(&set, 2);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C105 end-to-end game setup is valid");

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C105".to_owned(),
            },
        })
        .expect("C105 is played at Lessons in round 1");

        let mut steps = 0usize;
        while !(game.public.round == 4 && game.will_harvest_after_work()) {
            steps += 1;
            assert!(steps < 64, "engine work placements reach round 4 harvest");
            assert!(game.pending.is_none());
            let available = game.available_spaces();
            let space = SAFE_SPACES
                .iter()
                .copied()
                .find(|s| available.contains(s))
                .expect("four safe spaces cover non-final placements");
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("non-harvest safe work placement succeeds");
        }
        assert_eq!(game.public.round, 4);
        let p0_played = &game.public.players[0].played_cards;
        let p1_played = &game.public.players[1].played_cards;
        let owner_has = p0_played.iter().any(|id| id == "C105");
        let opp_has = p1_played.iter().any(|id| id == "C105");
        assert!(owner_has);
        assert!(!opp_has);

        // Give both seats ample stored food so family feeding (4 food for
        // family 2) is always paid from `StoredFood` in both arms, never
        // touching wood/reed/grain.
        for player in &mut game.public.players {
            player.supply.food = 30;
            player.supply.wood = 0;
            player.supply.reed = 0;
            player.supply.grain = 0;
        }
        let available = game.available_spaces();
        let final_space = SAFE_SPACES
            .iter()
            .copied()
            .find(|s| available.contains(s))
            .expect("the last safe space of round 4 is still unused");

        let mut buy_game = game;
        let mut decline_game = buy_game.clone();

        c105_run_last_worker_placement(&mut buy_game, final_space, true);
        c105_run_last_worker_placement(&mut decline_game, final_space, false);

        assert_eq!(buy_game.public.round, 5);
        assert_eq!(decline_game.public.round, 5);
        assert!(buy_game.pending.is_none());
        assert!(decline_game.pending.is_none());
        assert_eq!(c105_deltas(&buy_game, &decline_game), (-2, 1, 1, 1));
        let buy_p1_supply = &buy_game.public.players[1].supply;
        let decline_p1_supply = &decline_game.public.players[1].supply;
        assert_eq!(buy_p1_supply, decline_p1_supply);
    }

    /// C133 兵士 (Soldier): a free 3+-player occupation whose only effect is
    /// the exclusive stone+wood pair bonus. The 2-player preset and 2p
    /// dealing pool never see it; the 3p/4p dealing pools do.
    #[test]
    fn c133_registration_and_player_count_paths() {
        let set = set();
        let def = set
            .definition("C133")
            .expect("C133 must be registered from verified_band_c_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.contains(&CardEffect::EndGameBonus {
            rule: ScoreBonusRule::StoneWoodPairExclusive,
        }));
        assert!(def.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(crate::cards::verified_basic_card_set(2)
            .unwrap()
            .definition("C133")
            .is_none());
        assert!(crate::cards::card_set_for_game(2, true)
            .definition("C133")
            .is_none());
        for players in [3usize, 4] {
            assert!(crate::cards::card_set_for_game(players, true)
                .definition("C133")
                .is_some());
        }
    }

    /// C133 end-game scoring: 1 point per stone+wood pair (pair count), the
    /// unpaired remainder stays available for other scoring, and the real
    /// supply is never consumed — the paired resources stay in the stock.
    #[test]
    fn c133_scores_pairs_and_leaves_remainder_in_stock() {
        let set = set();
        let bonus_with = |stone: u32, wood: u32| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C133".into());
            p.supply.stone = stone;
            p.supply.wood = wood;
            (
                end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
                p.supply.stone,
                p.supply.wood,
            )
        };
        // 3 stone + 2 wood = 2 pairs = 2 points (spec case
        // C133-scoring-with-pairs); the leftover stone stays in the stock.
        assert_eq!(bonus_with(3, 2), (2, 3, 2));
        assert_eq!(bonus_with(1, 1), (1, 1, 1));
        assert_eq!(bonus_with(4, 4), (4, 4, 4));
        // No pair resource of one kind: nothing scores.
        assert_eq!(bonus_with(0, 5), (0, 0, 5));
        assert_eq!(bonus_with(5, 0), (0, 5, 0));

        let mut unowned = Player::new(0, 0);
        unowned.supply.stone = 2;
        unowned.supply.wood = 2;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&unowned, 0)),
            0
        );
    }

    /// The shared scoring pool: C133 spends min(stone, wood) pairs from it,
    /// leaving the remainder to other scoring sources; without a soldier
    /// effect the pool is untouched.
    #[test]
    fn c133_post_pair_pool_keeps_the_remainder() {
        let mut p = Player::new(0, 0);
        p.supply.stone = 3;
        p.supply.wood = 2;
        let pool = crate::cards::supply_after_soldier_pairs(&p.supply, 1);
        assert_eq!((pool.stone, pool.wood), (1, 0));
        let untouched = crate::cards::supply_after_soldier_pairs(&p.supply, 0);
        assert_eq!((untouched.stone, untouched.wood), (3, 2));
    }

    /// C133's exclusivity: the paired stone and wood leave the scoring pool,
    /// so A136 監督官's all-building-resources tier reads the pool after the
    /// pairs and never counts a resource C133 already scored.
    #[test]
    fn c133_pairs_are_exclusive_with_a136_thresholds() {
        let set = crate::cards::card_set_for_game(3, true);
        let mut holder = Player::new(0, 0);
        holder.played_cards.push("A136".into());
        holder.supply.stone = 2;
        holder.supply.wood = 2;
        holder.supply.clay = 1;
        holder.supply.reed = 1;
        // Without the soldier A136 reads the full stock:
        // min(2 wood, 1 clay, 1 reed, 2 stone) = 1 -> tier 1.
        assert_eq!(
            all_player_end_game_bonuses(&set, &[holder.clone()]),
            vec![1]
        );

        holder.played_cards.push("C133".into());
        // With the soldier the 2 automatic pairs empty the wood side of the
        // pool, so A136 scores nothing while C133 scores its own 2 points.
        assert_eq!(
            all_player_end_game_bonuses(&set, &[holder.clone()]),
            vec![0]
        );
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&holder, 0)),
            2
        );
    }

    /// With A136 and C133 both in play, the scoring-time craft reserve is
    /// chosen on the pair-exclusive pool: chasing a pre-pair A136 tier that
    /// the exclusivity rule voids must not beat the craft payment.
    #[test]
    fn c133_a136_craft_reserve_respects_the_pair_exclusive_pool() {
        let set = crate::cards::card_set_for_game(3, true);
        let mut p = Player::new(0, 0);
        p.played_cards.push("A136".into());
        p.played_cards.push("C133".into());
        p.improvements.push(crate::model::Improvement::Joinery);
        p.supply.wood = 3;
        p.supply.stone = 2;
        p.supply.clay = 2;
        p.supply.reed = 2;
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[p], 0),
            &set,
        )
        .unwrap();
        let score = &standings.scores[0];
        // Optimal play under the pair-exclusive rule: keeping the 3 wood and
        // 2 stone scores 2 soldier pairs (2 points) and leaves nothing in the
        // post-pair pool, so the A136 tier the soldier voids is not worth
        // chasing. Paying the 3 wood for the Joinery (tier 1, 1 craft point,
        // 0 pairs left) would yield only 1 point, so the allocator withholds
        // the wood. A pre-pair objective (A136 read before the soldier spends
        // the pool) would have overvalued the withheld-wood allocation for the
        // wrong reason; the pair-exclusive objective reaches the same reserve
        // through the pairs themselves.
        assert_eq!(score.categories["craft_bonus"], 0);
        assert_eq!(score.categories["card_bonus"], 2);
    }

    /// E124's per-wood/per-stone penalty still applies to the resources C133
    /// scored as pairs: they stay in the personal stock (BGA developer answer
    /// #101927, docs/rule-decisions.md E124 entry).
    #[test]
    fn c133_paired_resources_still_count_for_e124_penalty() {
        let set = crate::cards::card_set_for_game(3, true);
        let mut p = Player::new(0, 0);
        p.played_cards.push("C133".into());
        p.played_cards.push("E124".into());
        p.supply.stone = 1;
        p.supply.wood = 1;
        // 1 pair scores +1 for C133; the same stone and wood stay in the
        // stock, so E124 still deducts -2 for them.
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            -1
        );
    }

    /// Production-path game for the C072 tests: the band-C production
    /// fixture (seat 0 holds C072 among the dealt minors).
    fn c072_production_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let set = CardSet {
            definitions: production_definitions(),
        };
        Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set,
            production_hands("C072"),
        )
        .expect("C072 production game must set up")
    }

    /// Move two occupation cards from seat 0's hand into the played area,
    /// satisfying C072's MinimumOccupations(2) prerequisite.
    fn c072_give_two_occupations(game: &mut crate::model::Game) {
        let occupations: Vec<String> = game.cards.hands[0]
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .take(2)
            .cloned()
            .collect();
        assert_eq!(occupations.len(), 2, "seat 0 must hold occupations");
        game.cards.hands[0].retain(|id| !occupations.contains(id));
        game.public.players[0].played_cards.extend(occupations);
    }

    #[test]
    fn c072_definition_matches_printed_cost_prerequisite_and_effect() {
        let cards = set();
        let card = cards
            .definition("C072")
            .expect("C072 must be registered in verified_band_c_cards");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement));
    }

    /// Contract (Issue #2199, inheriting old PR #1147's scene): playing
    /// C072 at the Meeting Place pays its 1 food, immediately yields the
    /// planted field, then pauses on the granted Major-or-Minor action —
    /// with candidates computed after the yield, decline refused — and
    /// resolving the Fireplace2 major pays exactly its 2 clay.
    #[test]
    fn c072_end_to_end_yields_fields_and_executes_granted_major_improvement() {
        use crate::engine::{Action, Detail};
        use crate::model::{Improvement, Space, Tile};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut game = c072_production_game();
        c072_give_two_occupations(&mut game);
        {
            let p = &mut game.public.players[0];
            p.supply.food = 1;
            p.supply.clay = 2;
            p.supply.grain = 0;
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
        }

        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".into(),
            },
        };
        game.validate_action(&action)
            .expect("C072 play must be legal");
        let transition = game
            .apply_with_decisions(action)
            .expect("playing C072 should yield fields and pause on the grant");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "playing C072 must pause on the granted improvement action: {transition:?}"
        );

        // The field phase already ran: 1 grain yielded, cost paid, the
        // major not yet paid for.
        {
            let p = &game.public.players[0];
            assert_eq!(p.supply.grain, 1, "the field phase yields 1 grain");
            assert_eq!(
                p.farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1
                }
            );
            assert_eq!(p.supply.food, 0, "the printed 1-food cost is paid");
            assert_eq!(p.supply.clay, 2, "no improvement cost is paid yet");
            assert!(p.played_cards.iter().any(|id| id == "C072"));
        }

        let (options, declinable) = match &game
            .pending
            .as_ref()
            .expect("a decision must be pending")
            .kind
        {
            PendingKind::MajorOrMinorImprovementAction {
                source_card,
                options,
                trigger_space,
                declinable,
            } => {
                assert_eq!(source_card, "C072");
                assert_eq!(*trigger_space, Space::MeetingPlace);
                (options.clone(), *declinable)
            }
            other => panic!("expected the granted improvement action, got {other:?}"),
        };
        assert!(!declinable, "the printed grant is mandatory");
        let position = options
            .iter()
            .position(|option| {
                matches!(
                    option,
                    crate::pending::MajorOrMinorOption::Major { improvement_id, .. }
                        if improvement_id == &Improvement::Fireplace2.id().to_string()
                )
            })
            .expect("Fireplace2 (2 clay, exactly affordable) must be offered");

        // Declining is refused while candidates exist.
        assert!(
            game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: None
            })
            .is_err(),
            "a mandatory grant with candidates cannot be declined"
        );
        assert!(game.pending.is_some(), "the refusal keeps the decision");

        let transition = game
            .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: Some(position),
            })
            .expect("resolving the granted Fireplace2 purchase must succeed");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none(), "the decision is consumed");
        let p = &game.public.players[0];
        assert!(p.improvements.contains(&Improvement::Fireplace2));
        assert_eq!(p.supply.clay, 0, "Fireplace2 pays exactly its 2 clay");
        game.validate().expect("the resolved game must stay valid");
    }

    /// Scope contract for the immediate field phase (Issue #2199): it is
    /// the field phase itself — harvest-field card effects fire (C106's
    /// per-vegetable food), crops yield, and stones standing on fields
    /// are collected — for the owner only.
    #[test]
    fn c072_field_phase_runs_harvest_field_effects_yields_and_stones() {
        use crate::engine::{Action, Detail};
        use crate::model::{Space, Tile};
        use crate::pending::Transition;

        let mut game = c072_production_game();
        c072_give_two_occupations(&mut game);
        {
            let p = &mut game.public.players[0];
            // C106 Potato Harvester: +1 food per vegetable harvested in
            // the field phase.
            p.played_cards.push("C106".into());
            p.supply.food = 1;
            // Exactly Fireplace2's price, so the granted action has a
            // candidate and the play pauses (as in the E2E contract test).
            p.supply.clay = 2;
            p.supply.grain = 0;
            p.supply.vegetable = 0;
            p.supply.stone = 0;
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            p.farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            p.farm[3].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            p.farm[3].field_stones = 2;
        }
        // Witness: the opponent's identical field must not yield.
        game.public.players[1].farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        game.public.players[1].supply.grain = 0;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C072".into(),
                },
            })
            .expect("playing C072 with candidates available must pause on the grant");
        assert!(matches!(transition, Transition::Paused(_)));

        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, 1, "the grain field yields 1");
        assert_eq!(p.supply.vegetable, 1, "the vegetable field yields 1");
        assert_eq!(
            p.supply.food, 1,
            "1 food cost paid, then C106's +1 field-phase food"
        );
        assert_eq!(p.supply.stone, 2, "stones standing on fields are collected");
        assert_eq!(p.farm[3].field_stones, 0, "collected stones reset");
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "a 1-vegetable field empties after yielding"
        );

        let opponent = &game.public.players[1];
        assert_eq!(opponent.supply.grain, 0, "only the owner's farm yields");
        assert_eq!(
            opponent.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1
            }
        );
    }

    /// With no legal candidate (every major unaffordable, every hand
    /// minor unaffordable), the mandatory grant resolves without pausing:
    /// the field phase still yields and the play completes.
    #[test]
    fn c072_without_legal_improvement_candidate_resolves_without_pausing() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space, Tile};
        use crate::pending::Transition;

        let c072 = set()
            .definition("C072")
            .expect("C072 must be registered")
            .clone();
        let filler = |id: String, kind: CardKind, cost: Vec<(Good, u32)>| CardDefinition {
            use_limit: None,
            id,
            kind,
            cost,
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        let mut definitions = vec![c072];
        for index in 0..13 {
            definitions.push(filler(
                format!("C072FXM{index}"),
                CardKind::MinorImprovement,
                vec![(Good::Wood, 1)],
            ));
        }
        for index in 0..14 {
            definitions.push(filler(
                format!("C072FXO{index}"),
                CardKind::Occupation,
                vec![],
            ));
        }
        let set = CardSet { definitions };
        set.validate(2)
            .expect("the C072 no-candidate set must be valid");

        let mut seat0 = vec!["C072".to_string()];
        seat0.extend((0..6).map(|index| format!("C072FXM{index}")));
        seat0.extend((0..7).map(|index| format!("C072FXO{index}")));
        let mut seat1: Vec<String> = (7..14).map(|index| format!("C072FXO{index}")).collect();
        seat1.extend((6..13).map(|index| format!("C072FXM{index}")));
        assert_eq!(seat0.len(), 14);
        assert_eq!(seat1.len(), 14);

        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![seat0, seat1],
        )
        .expect("the C072 no-candidate game must set up");
        assert_eq!(game.public.active_player, 0);
        c072_give_two_occupations(&mut game);
        {
            let p = &mut game.public.players[0];
            p.supply.food = 1;
            p.supply.wood = 0;
            p.supply.clay = 0;
            p.supply.stone = 0;
            p.supply.reed = 0;
            p.supply.grain = 0;
            p.supply.vegetable = 0;
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }

        let transition = game
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C072".into(),
                },
            })
            .expect("playing C072 with no candidate must still succeed");
        assert_eq!(
            transition,
            Transition::Completed,
            "no legal candidate means no pause"
        );
        assert!(game.pending.is_none());
        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, 1, "the field phase still yields");
        assert_eq!(p.supply.food, 0, "the printed cost is still paid");
        assert!(p.played_cards.iter().any(|id| id == "C072"));
    }

    /// The printed prerequisite (2 occupations) gates the play itself:
    /// without it the play is rejected and nothing changes.
    #[test]
    fn c072_play_without_two_occupations_is_rejected() {
        use crate::engine::{Action, Detail};
        use crate::model::{Space, Tile};

        let mut game = c072_production_game();
        {
            let p = &mut game.public.players[0];
            p.supply.food = 1;
            p.supply.grain = 0;
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }

        let result = game.apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".into(),
            },
        });
        assert!(
            result.is_err(),
            "the occupation prerequisite must gate the play"
        );
        assert!(game.pending.is_none());
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, 1, "a rejected play pays nothing");
        assert_eq!(p.supply.grain, 0, "a rejected play yields nothing");
        assert!(game.cards.hands[0].iter().any(|id| id == "C072"));
    }
}

#[cfg(test)]
mod c024_web_replay_regression {
    use crate::breeding::BreedingPlan;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail, Plant};
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Crop, Game, Space};
    use crate::web::Session;
    use serde_json::json;

    fn game_with_bed() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition("C024").is_some());
        let mut hands = vec![vec!["C024".to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C024");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                hand.extend(definitions.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play(game: &mut Game, space: Space, detail: Detail) {
        let actor = game.public.active_player;
        let round = game.public.round;
        game.apply(Action { space, detail })
            .unwrap_or_else(|err| panic!("R{round} seat{actor} {space:?}: {err}"));
    }

    fn fallback(game: &Game) -> Space {
        let legal = game.legal_spaces();
        [
            Space::DayLaborer,
            Space::ClayPit,
            Space::Fishing,
            Space::ReedBank,
            Space::Forest,
            Space::GrainSeeds,
            Space::WesternQuarry,
            Space::EasternQuarry,
            Space::MeetingPlace,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .expect("a base fallback")
    }

    fn bed() -> Detail {
        Detail::PlayMinor {
            card_id: "C024".to_owned(),
        }
    }

    fn until_harvest(room_before_r7: bool) -> Game {
        let mut game = game_with_bed();
        let before = game.save_json().unwrap();
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: bed()
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), before);
        let mut planted = false;
        let mut purchased = false;
        while game.public.round < 7 || !game.will_harvest_after_work() {
            assert!(game.public.round <= 7);
            let p = &game.public.players[0];
            let round = game.public.round;
            let legal = game.legal_spaces();
            let action = if round == 6
                && game.public.active_player == 1
                && legal.contains(&Space::MeetingPlace)
            {
                Some((Space::MeetingPlace, Detail::None))
            } else if game.public.active_player == 0
                && p.farm_fields() == 0
                && legal.contains(&Space::Farmland)
            {
                Some((Space::Farmland, Detail::Plow { cell: 2 }))
            } else if game.public.active_player == 0
                && !planted
                && p.supply.grain == 0
                && legal.contains(&Space::GrainSeeds)
            {
                Some((Space::GrainSeeds, Detail::None))
            } else if game.public.active_player == 0
                && !planted
                && p.farm_fields() == 1
                && p.supply.grain > 0
                && legal.contains(&Space::GrainUtilization)
            {
                planted = true;
                Some((
                    Space::GrainUtilization,
                    Detail::Sow {
                        plantings: vec![Plant {
                            cell: 2,
                            crop: Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    },
                ))
            } else if game.public.active_player == 0
                && planted
                && !purchased
                && round >= 5
                && legal.contains(&Space::MeetingPlace)
            {
                purchased = true;
                Some((Space::MeetingPlace, bed()))
            } else if game.public.active_player == 0
                && p.supply.wood < 5
                && p.rooms() < 3
                && legal.contains(&Space::Forest)
            {
                Some((Space::Forest, Detail::None))
            } else if game.public.active_player == 0
                && p.supply.reed < 2
                && p.rooms() < 3
                && legal.contains(&Space::ReedBank)
            {
                Some((Space::ReedBank, Detail::None))
            } else if game.public.active_player == 0
                && room_before_r7
                && p.rooms() < 3
                && p.supply.wood >= 5
                && p.supply.reed >= 2
                && legal.contains(&Space::FarmExpansion)
            {
                Some((
                    Space::FarmExpansion,
                    Detail::Build {
                        rooms: vec![6],
                        stables: vec![],
                    },
                ))
            } else {
                None
            };
            let (space, detail) = action.unwrap_or_else(|| (fallback(&game), Detail::None));
            play(&mut game, space, detail);
            if purchased {
                assert!(game.public.players[0].c024_next_harvest_family_growth);
            }
        }
        assert!(planted && purchased);
        assert_eq!(
            game.public.players[0].rooms(),
            if room_before_r7 { 3 } else { 2 }
        );
        assert_eq!(game.public.players[0].family, 2);
        game
    }

    #[test]
    fn c024_current_reservation_replays_and_normal_r7_web_feeds_the_newborn() {
        for has_room in [true, false] {
            let game = until_harvest(has_room);
            assert_eq!(game.public.active_player, 0);
            assert!(game.public.players[0].c024_next_harvest_family_growth);

            let original = game.save_json().unwrap();
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut envelope = session.export_save().unwrap();
            envelope["game"] = serde_json::from_str(&original).unwrap();
            session.import_save(&envelope).unwrap();

            let mut inconsistent = envelope.clone();
            inconsistent["game"]["public"]["players"][0]["c024_next_harvest_family_growth"] =
                json!(false);
            let error = session.import_save(&inconsistent).unwrap_err();
            assert!(error.contains("saved C024 harvest reservation differs"));
            assert_eq!(session.export_save().unwrap(), envelope);

            session
                .play(&json!({"space": fallback(&game), "detail": "None"}))
                .unwrap();
            let view = session.view();
            assert_eq!(view["harvest"]["phase"], "feeding");
            assert_eq!(
                view["harvest"]["preview"]["players"][0]["newborns"],
                u8::from(has_room)
            );
            assert_eq!(view["feeding_hints"]["owed_food"], 4 + u32::from(has_room));

            session
                .harvest(&json!({"feeding": FeedingPlan::default()}))
                .unwrap();
            let view = session.view();
            assert_eq!(view["harvest"]["phase"], "breeding");
            let player =
                serde_json::from_value(view["harvest"]["preview"]["players"][0].clone()).unwrap();
            session
                .harvest(&json!({"breeding": BreedingPlan::simple(&player)}))
                .unwrap();

            let final_save = session.export_save().unwrap();
            session.import_save(&final_save).unwrap();
            let replay = Game::load_json(&final_save["game"].to_string()).unwrap();
            assert_eq!(replay.public.round, 8);
            assert_eq!(replay.public.players[0].family, 2 + u8::from(has_room));
            assert_eq!(replay.public.players[1].family, 2);
            assert!(!replay.public.players[0].c024_next_harvest_family_growth);
            let mut rearmed = final_save.clone();
            rearmed["game"]["public"]["players"][0]["c024_next_harvest_family_growth"] =
                json!(true);
            let error = session.import_save(&rearmed).unwrap_err();
            assert!(error.contains("saved C024 harvest reservation differs"));
            assert_eq!(session.export_save().unwrap(), final_save);
        }
    }
}

/// C070 レタス畑 (Lettuce Patch) — data/bga-card-tests/C070.json contract
/// cases (C070-field, C070-grain-rejected, C070-cook, C070-decline-conversion,
/// C070-two-vegetables, C070-plow-adjacency) plus the fail-closed plan check.
/// The field registration and the harvest conversion are wired in
/// `card_zones::play_from_hand_in_round` and
/// `harvest::Game::harvest_fields_for_plans` (E072/D126 inline-hook shape).
#[cfg(test)]
mod c070_lettuce_patch_tests {
    use crate::card_field::{
        register_card_field, resow_card_field_free, sow_card_field, CardFieldCrop, CardFieldSpec,
        SowHarvestLike,
    };
    use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
    use crate::cards::{card_set_for_game, verified_band_c_cards, CardSet};
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Crop, Game, Tile};

    fn c070_definition() -> crate::cards::CardDefinition {
        verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C070")
            .expect("C070 must be defined in verified_band_c_cards")
    }

    /// A game whose card set carries exactly the C070 definition (no other
    /// harvest-window cards, so `harvest` never pauses on unrelated offers).
    fn c070_game() -> Game {
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![c070_definition()]));
        game.public.round = 4;
        game
    }

    /// Per-seat plans for a 2-player `Config::default()` game: seat 0 carries
    /// the given plan, seat 1 declines everything.
    fn plans_for_two(seat0: FeedingPlan) -> Vec<FeedingPlan> {
        vec![seat0, FeedingPlan::default()]
    }

    /// Give seat 0 the played C070 with its registered card field.
    fn play_c070(game: &mut Game) {
        game.cards.hands[0] = vec!["C070".to_owned()];
        let mut improvement_market = Vec::new();
        let mut ctx = CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut improvement_market,
        };
        play_from_hand_in_round(&mut ctx, 0, "C070", game.public.round)
            .expect("C070 play resolves");
    }

    #[test]
    fn c070_definition_matches_printed_text_and_joins_the_pool() {
        let card = c070_definition();
        assert_eq!(card.kind, crate::cards::CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            crate::cards::CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(3)
            }
        )));
        // C070 enters the shared registry pool, so it is dealt like any other
        // band C minor improvement.
        assert!(card_set_for_game(2, true).definition("C070").is_some());
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(registry.iter().any(|entry| entry.external_id == "C070"));
    }

    /// Contract case `C070-field`: playing the card registers one
    /// vegetable-only virtual card field, not a farmyard grid cell.
    #[test]
    fn c070_play_registers_one_vegetable_only_card_field_exactly_once() {
        let mut game = c070_game();
        play_c070(&mut game);

        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec!["C070".to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = &owner.card_fields[0];
        assert_eq!(field.spec.card_id, "C070");
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 1);
        assert_eq!(field.spec.allowed_crops, vec![CardFieldCrop::Vegetable]);
        assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::LikeVegetable);
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None]);

        // A duplicate registration fails closed (the deck holds one copy).
        assert!(register_card_field(
            &mut game.public.players[0],
            CardFieldSpec::vegetable_only("C070"),
        )
        .is_err());
    }

    /// Contract case `C070-grain-rejected`: sowing grain on the card field is
    /// illegal; the vegetable sow is the legal shape (2 placed, 1 paid).
    #[test]
    fn c070_grain_is_rejected_but_vegetables_sow_like_vegetables() {
        let mut game = c070_game();
        play_c070(&mut game);
        let p = &mut game.public.players[0];
        p.supply.grain = 1;
        p.supply.vegetable = 1;

        let grain = sow_card_field(p, "C070", 0, CardFieldCrop::Grain, false);
        assert!(grain.is_err(), "vegetables only: grain must be rejected");
        assert_eq!(p.total_card_field_goods(), 0);

        sow_card_field(p, "C070", 0, CardFieldCrop::Vegetable, false)
            .expect("vegetable sow succeeds");
        assert_eq!(p.supply.grain, 1, "grain stock untouched");
        assert_eq!(p.supply.vegetable, 0, "one vegetable paid from supply");
        let planting = p.card_fields[0].slots[0].expect("slot sown");
        assert_eq!(planting.crop, CardFieldCrop::Vegetable);
        assert_eq!(planting.remaining, 2, "vegetable stack size is 2");
    }

    /// Contract case `C070-cook`: the harvested vegetable may immediately be
    /// turned into 4 food (plan-driven, one per harvested vegetable).
    #[test]
    fn c070_cook_turns_the_harvested_vegetable_into_four_food() {
        let mut game = c070_game();
        play_c070(&mut game);
        let p = &mut game.public.players[0];
        resow_card_field_free(p, "C070", 0, CardFieldCrop::Vegetable).unwrap();
        // The contract stands exactly 1 vegetable on the card field; the
        // vegetable stack is 2, so trim it to the fixture shape.
        p.card_fields[0].slots[0].as_mut().unwrap().remaining = 1;
        let (food_before, vegetable_before) = (p.supply.food, p.supply.vegetable);

        let plan = FeedingPlan {
            c070_cook: 1,
            ..FeedingPlan::default()
        };
        game.harvest_fields_with_plan(&plans_for_two(plan)).unwrap();

        let p = &game.public.players[0];
        // The field phase yielded the vegetable and the conversion cooked it.
        assert_eq!(p.supply.food, food_before + 4);
        assert_eq!(p.supply.vegetable, vegetable_before);
        assert_eq!(p.card_fields[0].slots, vec![None]);
    }

    /// Contract case `C070-decline-conversion`: declining keeps the vegetable.
    #[test]
    fn c070_decline_conversion_keeps_the_vegetable() {
        let mut game = c070_game();
        play_c070(&mut game);
        let p = &mut game.public.players[0];
        resow_card_field_free(p, "C070", 0, CardFieldCrop::Vegetable).unwrap();
        p.card_fields[0].slots[0].as_mut().unwrap().remaining = 1;
        let (food_before, vegetable_before) = (p.supply.food, p.supply.vegetable);

        game.harvest_fields_with_plan(&plans_for_two(FeedingPlan::default()))
            .unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food_before);
        assert_eq!(p.supply.vegetable, vegetable_before + 1);
    }

    /// Contract case `C070-two-vegetables` (corrected fixture): the card is
    /// ONE field, and a field phase yields one vegetable from it, so two
    /// harvested vegetables resolve across two field phases — 4 food each,
    /// 8 in total.
    #[test]
    fn c070_two_vegetables_across_two_field_phases_give_eight_food() {
        let mut game = c070_game();
        play_c070(&mut game);
        let p = &mut game.public.players[0];
        resow_card_field_free(p, "C070", 0, CardFieldCrop::Vegetable).unwrap();
        let (food_before, _) = (p.supply.food, p.supply.vegetable);

        let plan = FeedingPlan {
            c070_cook: 1,
            ..FeedingPlan::default()
        };
        let plans = plans_for_two(plan.clone());
        game.harvest_fields_with_plan(&plans).unwrap();
        game.harvest_fields_with_plan(&plans).unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food_before + 8);
        assert_eq!(p.card_fields[0].slots, vec![None]);
        // A plan that wants more than this phase harvested stays clamped: the
        // emptied field yields nothing, so a third phase converts nothing.
        let greedy = FeedingPlan {
            c070_cook: 5,
            ..FeedingPlan::default()
        };
        game.harvest_fields_with_plan(&plans_for_two(greedy))
            .unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before + 8);
    }

    /// Contract case `C070-plow-adjacency`: the card field is not a farmyard
    /// grid cell, so it never serves as the adjacency source for a new field.
    #[test]
    fn c070_plow_adjacency_reads_board_fields_only() {
        let mut game = c070_game();
        play_c070(&mut game);
        let p = &mut game.public.players[0];
        assert_eq!(p.fields(), 1, "the card field counts as 1 field");
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        // Cell 8 touches no board field: the plow is rejected even though the
        // player "has" the card field. Cell 3 touches the board field at 2.
        assert!(crate::engine::plow_at(p, 8, true).is_err());
        crate::engine::plow_at(p, 3, true).expect("adjacent to the board field");

        // With no board field at all the FIRST plow stays free — the card
        // field never forces adjacency onto a non-existent cell.
        let mut fresh = c070_game();
        play_c070(&mut fresh);
        let p = &mut fresh.public.players[0];
        assert_eq!(p.farm_fields(), 0);
        crate::engine::plow_at(p, 14, true).expect("first plow needs no adjacency");
    }

    /// A conversion plan without the played card fails closed instead of
    /// silently converting supply vegetables.
    #[test]
    fn c070_plan_without_the_played_card_fails_closed() {
        let mut game = c070_game();
        let p = &mut game.public.players[0];
        p.supply.vegetable = 1;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let plan = FeedingPlan {
            c070_cook: 1,
            ..FeedingPlan::default()
        };
        let error = game
            .harvest_fields_with_plan(&plans_for_two(plan))
            .expect_err("conversion requires a played C070");
        assert!(error.contains("c070 conversion requires a played C070"));
    }
}

/// C094 厩掃除人 (Stable Cleaner): anytime Build Stables without a person,
/// 1 wood + 1 food per stable on legal stable sites, with atomic rejection
/// of illegal locations, insufficient payment, and the 4-stable farm limit.
/// Both own-turn windows, the other-player-turn window, and the stable-build
/// effects of other cards are exercised; harvest/inter-round windows stay
/// unresolved pending Issue #2677.
#[cfg(test)]
mod c094_stable_cleaner_tests {
    use crate::cards::{
        card_set_for_game, verified_band_c_cards, verified_basic_card_set, AnytimeActionKind,
        AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind, CommitBoundary,
        PostPlayDestination,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Animal, Config, Game, Good, Pasture, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind, Transition};

    fn game_with_c094() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|card| card.id == "C094"),
        );
        let config = Config {
            players: 2,
            seed: 94,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "C094");
        }
        game.cards.undealt.retain(|id| id != "C094");
        game.public.players[0].played_cards.push("C094".to_owned());
        game.public.active_player = 0;
        game
    }

    fn build_action(count: u8, cells: &[usize]) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "C094".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::BuildStables {
                count,
                cells: cells.to_vec(),
            },
        }
    }

    #[test]
    fn c094_definition_matches_printed_spec() {
        let def = verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C094")
            .expect("C094 must be in verified_band_c_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.effects.len(), 1);
        match &def.effects[0] {
            CardEffect::Anytime(spec) => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                        AnytimeWindowKind::OtherPlayerTurn,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::BuildStablesWithoutPerson {
                        cost_per_stable: vec![(Good::Wood, 1), (Good::Food, 1)],
                        max_stables_per_use: 4,
                    }
                );
            }
            other => panic!("C094 effect must be Anytime, got {other:?}"),
        }
    }

    #[test]
    fn c094_build_one_stable_pays_wood_and_food_no_person() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        p.farm[14].tile = Tile::Empty;
        p.supply.set(Good::Wood, 1);
        p.supply.set(Good::Food, 1);
        let workers_before = game.public.workers_placed.clone();
        let before = game.save_json().expect("save before");

        let action = build_action(1, &[14]);
        assert!(game.legal_anytime_actions(0).contains(&action));
        assert!(game.legal_anytime_actions(1).is_empty());
        game.apply_free(0, action)
            .expect("C094 one stable should succeed");

        let p = &game.public.players[owner];
        assert_eq!(p.supply.get(Good::Wood), 0);
        assert_eq!(p.supply.get(Good::Food), 0);
        assert!(p.farm[14].stable);
        assert_eq!(game.public.workers_placed, workers_before);
        assert_ne!(game.save_json().expect("save after"), before);
    }

    #[test]
    fn c094_build_two_stables_cost_per_stable() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        p.farm[13].tile = Tile::Empty;
        p.farm[14].tile = Tile::Empty;
        p.supply.set(Good::Wood, 2);
        p.supply.set(Good::Food, 2);

        let action = build_action(2, &[13, 14]);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("C094 two stables should succeed");

        let p = &game.public.players[owner];
        assert_eq!(p.supply.get(Good::Wood), 0);
        assert_eq!(p.supply.get(Good::Food), 0);
        assert!(p.farm[13].stable);
        assert!(p.farm[14].stable);
        assert_eq!(p.occupied_stables(), 2);
    }

    #[test]
    fn c094_insufficient_resources_rejected_atomically() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        p.farm[14].tile = Tile::Empty;
        p.supply.set(Good::Wood, 1);
        p.supply.set(Good::Food, 0); // missing food
        let before = game.save_json().expect("save before");

        assert!(game.apply_free(0, build_action(1, &[14])).is_err());
        assert_eq!(game.save_json().expect("save after"), before);
        assert!(!game.public.players[owner].farm[14].stable);
        assert_eq!(game.public.players[owner].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 0);
    }

    #[test]
    fn c094_illegal_location_rejected_atomically() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        p.farm[14].tile = Tile::Room; // not a legal stable site
        p.supply.set(Good::Wood, 1);
        p.supply.set(Good::Food, 1);
        let before = game.save_json().expect("save before");

        assert!(game.apply_free(0, build_action(1, &[14])).is_err());
        assert_eq!(game.save_json().expect("save after"), before);
        assert!(!game.public.players[owner].farm[14].stable);
    }

    #[test]
    fn c094_builds_on_pasture_site_without_person() {
        // The spec's placement scope is an empty or pasture cell; the empty
        // branch is covered by the tests above, so pin the pasture branch
        // (Issue #3344): one stable on a fenced pasture cell, 1 wood + 1
        // food, and no person placed.
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let workers_before = game.public.workers_placed.clone();
        {
            let p = &mut game.public.players[owner];
            p.farm[1].tile = Tile::Pasture { id: 0 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![1],
                animal: None,
                quantity: 0,
            });
            p.fences = crate::model::pasture_border(&[1]);
            p.supply.set(Good::Wood, 1);
            p.supply.set(Good::Food, 1);
        }

        let action = build_action(1, &[1]);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("C094 one stable on a pasture should succeed");

        let p = &game.public.players[owner];
        assert!(p.farm[1].stable);
        assert!(matches!(p.farm[1].tile, Tile::Pasture { id: 0 }));
        assert_eq!(p.occupied_stables(), 1);
        assert_eq!(p.supply.get(Good::Wood), 0);
        assert_eq!(p.supply.get(Good::Food), 0);
        assert_eq!(game.public.workers_placed, workers_before);
    }

    #[test]
    fn c094_count_beyond_max_rejected() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        p.supply.set(Good::Wood, 20);
        p.supply.set(Good::Food, 20);
        let before = game.save_json().expect("save before");

        assert!(game
            .apply_free(0, build_action(5, &[0, 1, 2, 3, 4]))
            .is_err());
        assert_eq!(game.save_json().expect("save after"), before);
    }

    #[test]
    fn c094_exceeds_farm_stable_limit_rejected() {
        let mut game = game_with_c094();
        let owner = game.public.active_player;
        let p = &mut game.public.players[owner];
        // Pre-build 3 stables directly so only 1 remains in the 4-stable limit.
        for &cell in &[12, 13, 14] {
            p.farm[cell].tile = Tile::Empty;
            p.farm[cell].stable = true;
        }
        assert_eq!(p.occupied_stables(), 3);
        p.supply.set(Good::Wood, 2);
        p.supply.set(Good::Food, 2);
        let before = game.save_json().expect("save before");

        // Cells 1 and 2 are both legal sites, so only the farm limit can reject
        // the pair: one more stable is offered, two are not.
        let legal = game.legal_anytime_actions(0);
        assert!(legal.contains(&build_action(1, &[1])));
        assert!(!legal.contains(&build_action(2, &[1, 2])));
        assert!(game.apply_free(0, build_action(2, &[1, 2])).is_err());
        assert_eq!(game.save_json().expect("save after"), before);
        assert_eq!(game.public.players[owner].supply.get(Good::Wood), 2);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 2);
    }

    #[test]
    fn c094_open_on_other_player_turn() {
        let mut game = game_with_c094();
        game.public.players[0].farm[14].tile = Tile::Empty;
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Food, 1);
        game.public.active_player = 1;
        let action = build_action(1, &[14]);
        assert!(game.legal_anytime_actions(0).contains(&action));
        assert!(game.legal_anytime_actions(1).is_empty());
        game.apply_free(0, action)
            .expect("C094 should be usable on another player's turn");
        assert!(game.public.players[0].farm[14].stable);
        assert_eq!(game.public.active_player, 1);
    }

    /// Four-player game (D166/D168/A167 are printed for four) where seat 0
    /// owns C094 and `extra`, is about to act, and can pay for any build here.
    fn four_player_game_with(extra: &[&str]) -> Game {
        let set = card_set_for_game(4, true);
        let mut played = vec!["C094"];
        played.extend_from_slice(extra);
        for id in &played {
            assert!(set.definition(id).is_some(), "{id} must be in the pool");
        }
        let config = Config {
            players: 4,
            seed: 94,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| !played.contains(&id.as_str()));
        }
        game.cards
            .undealt
            .retain(|id| !played.contains(&id.as_str()));
        let owner = &mut game.public.players[0];
        for id in played {
            owner.played_cards.push(id.to_owned());
        }
        owner.supply.set(Good::Wood, 12);
        owner.supply.set(Good::Reed, 2);
        owner.supply.set(Good::Food, 8);
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("ordinary placement");
    }

    fn farm_expansion(rooms: &[usize], stables: &[usize]) -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: rooms.to_vec(),
                stables: stables.to_vec(),
            },
        }
    }

    fn cattle(game: &Game) -> u32 {
        game.public.players[0].animal_count(Animal::Cattle)
    }

    #[test]
    fn c094_mixed_or_duplicate_sites_reject_the_whole_batch() {
        let mut game = game_with_c094();
        let p = &mut game.public.players[0];
        p.supply.set(Good::Wood, 2);
        p.supply.set(Good::Food, 2);
        let before = game.save_json().expect("save before");

        // Cell 1 is legal; cell 0 is a starting room.
        for cells in [[1, 0], [1, 1]] {
            assert!(game.apply_free(0, build_action(2, &cells)).is_err());
            assert_eq!(game.save_json().expect("save after"), before);
        }
    }

    #[test]
    fn c094_is_open_after_work_but_not_during_a_pending_decision() {
        let mut game = game_with_c094();
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Food, 1);
        let action = build_action(1, &[1]);

        let mut paused = game.clone();
        paused.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::Custom {
                source_card: "TEST".into(),
                payload: serde_json::Value::Null,
            },
            paused.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(paused.legal_anytime_actions(0).is_empty());
        assert!(paused.apply_free(0, action.clone()).is_err());
        assert!(!paused.public.players[0].farm[1].stable);

        // The A071/D013 fixture for an explicitly retained own turn.
        game.public.work_quota[0] = 2;
        game.commit_worker_placement(0, Space::DayLaborer);
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("C094 should build after the placement");
        assert!(game.public.players[0].farm[1].stable);
    }

    #[test]
    fn c094_collects_a040_clay_from_the_stable_site() {
        let mut game = four_player_game_with(&["A040"]);
        game.public.players[0].farm[1].clay_tokens = 1;

        game.apply_free(0, build_action(1, &[1])).expect("C094");

        let owner = &game.public.players[0];
        assert_eq!(owner.farm[1].clay_tokens, 0);
        // C094 costs 1 food; A040 exchanges the clay for 2 food.
        assert_eq!(owner.supply.food, 8 - 1 + 2);
    }

    #[test]
    fn c094_settles_stable_build_effects_once_per_build() {
        let mut game = four_player_game_with(&["A043", "A074", "C056", "D168"]);

        game.apply_free(0, build_action(2, &[1, 2])).expect("C094");

        let deliveries = |game: &Game| -> Vec<(u8, Vec<String>)> {
            game.public.players[0]
                .round_space_deliveries
                .iter()
                .map(|(round, entries)| {
                    let ids = entries.iter().map(|entry| entry.card_id.clone());
                    (*round, ids.collect())
                })
                .collect()
        };
        let both = vec!["A043".to_owned(), "A074".to_owned()];
        let expected: Vec<_> = (2_u8..=4).map(|round| (round, both.clone())).collect();
        assert_eq!(deliveries(&game), expected);
        // C056 pays 1 food for each of the first two stables.
        assert_eq!(game.public.players[0].supply.food, 8 - 2 + 2);
        // D168 pays 1 cattle for the 2nd stable.
        assert_eq!(cattle(&game), 1);

        // The post-work scan of the same turn must not pay them again.
        place(&mut game, Space::ClayPit);
        assert_eq!(deliveries(&game), expected);
        assert_eq!(game.public.players[0].supply.food, 8);
        assert_eq!(cattle(&game), 1);
    }

    #[test]
    fn c094_d166_counts_the_whole_turn_and_pays_once() {
        // 1 + 1 through C094 reaches the threshold; two more pay nothing.
        let mut game = four_player_game_with(&["D166"]);
        game.apply_free(0, build_action(1, &[1])).expect("first");
        assert_eq!(cattle(&game), 0);
        game.apply_free(0, build_action(1, &[2])).expect("second");
        assert_eq!(cattle(&game), 1);
        game.apply_free(0, build_action(2, &[3, 4])).expect("rest");
        assert_eq!(cattle(&game), 1);

        // C094 stables combine with the placed action of the same turn.
        let mut mixed = four_player_game_with(&["D166"]);
        mixed.apply_free(0, build_action(1, &[1])).expect("C094");
        mixed.apply(farm_expansion(&[], &[2])).expect("placed");
        assert_eq!(cattle(&mixed), 1);

        // A turn already paid through C094 is not paid by the placed action.
        let mut paid = four_player_game_with(&["D166"]);
        paid.apply_free(0, build_action(2, &[1, 2])).expect("C094");
        assert_eq!(cattle(&paid), 1);
        paid.apply(farm_expansion(&[], &[3, 4])).expect("placed");
        assert_eq!(cattle(&paid), 1);
    }

    #[test]
    fn c094_d166_does_not_combine_two_turns() {
        let mut game = four_player_game_with(&["D166"]);
        game.apply_free(0, build_action(1, &[1])).expect("one");
        for space in [
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::ClayPit,
            Space::Forest,
        ] {
            place(&mut game, space);
        }
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.active_player, 0);
        game.apply_free(0, build_action(1, &[2])).expect("two");
        assert_eq!(cattle(&game), 0);
    }

    #[test]
    fn c094_stable_counts_for_a167_and_b027_in_the_same_turn() {
        // A167: a C094 stable plus a room from the placed action.
        let mut breeder = four_player_game_with(&["A167"]);
        breeder.apply_free(0, build_action(1, &[2])).expect("C094");
        assert!(breeder.pending.is_none());
        let step = breeder
            .apply_with_decisions(farm_expansion(&[1], &[]))
            .expect("room build");
        let Transition::Paused(decision) = step else {
            panic!("A167 must offer its animal");
        };
        assert!(matches!(
            &decision.kind,
            PendingKind::ChooseAnimalPlacement { source_card, .. } if source_card == "A167"
        ));

        // B027: the offer opens after a turn whose only build was C094's.
        let mut toolbox = four_player_game_with(&["B027"]);
        toolbox.apply_free(0, build_action(1, &[1])).expect("C094");
        assert!(toolbox.pending.is_none());
        let step = toolbox
            .apply_with_decisions(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .expect("ordinary placement");
        let Transition::Paused(decision) = step else {
            panic!("B027 must offer a workshop");
        };
        assert!(matches!(
            &decision.kind,
            PendingKind::AfterTurnBuildWorkshop { source_card, .. } if source_card == "B027"
        ));
    }

    /// Unrigged route: C094 is played at Lessons and paid from goods the seat
    /// really took, so the log alone must rebuild the same state.
    #[test]
    fn c094_build_survives_save_load_and_replay() {
        let cards = card_set_for_game(2, true);
        let mut hands = vec![vec!["C094".to_owned()], Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut rest = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C094");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let filled = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(rest.by_ref().take(7 - filled).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            seed: 94,
            ..Config::default()
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            cards.clone(),
            hands.clone(),
            0,
        )
        .expect("game setup");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C094".to_owned(),
            },
        })
        .expect("play C094");
        for space in [Space::DayLaborer, Space::Forest, Space::ClayPit] {
            place(&mut game, space);
        }
        assert_eq!(game.public.active_player, 0);
        let wood = game.public.players[0].supply.wood;
        let food = game.public.players[0].supply.food;
        game.apply_free(0, build_action(1, &[1])).expect("C094");
        assert_eq!(game.public.players[0].supply.wood, wood - 1);
        assert_eq!(game.public.players[0].supply.food, food - 1);

        // Mid-turn (the same-turn counter is live) and after the turn ended.
        for finish_turn in [false, true] {
            if finish_turn {
                place(&mut game, Space::GrainSeeds);
            }
            let restored = Game::load_json(&game.save_json().expect("save")).expect("load");
            assert_eq!(restored.public, game.public);
            let replayed = Game::replay_with_setup_and_start_player(
                config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &game.log.events,
            )
            .expect("replay");
            assert_eq!(replayed.public, game.public);
            assert_eq!(replayed.integrity_hash(), game.integrity_hash());
        }
    }

    #[test]
    fn c130_uses_the_grove_hollow_pair() {
        let definitions = crate::cards::verified_band_c_cards();
        let definition = definitions
            .iter()
            .find(|card| card.id == "C130")
            .expect("C130 is in the verified band C set");
        match definition.effects.get(1) {
            Some(crate::cards::CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
                pair,
                ..
            }) => {
                assert_eq!(*pair, crate::accum_hetero_ops::SpacePair::GroveHollow);
            }
            other => panic!("unexpected C130 effect: {other:?}"),
        }
    }

    mod c003_engine_tests {
        use crate::engine::action_grant_tests::draft;
        use crate::engine::{Action, Detail};
        use crate::model::{Game, Space};
        use crate::pending::{PendingResolution, Transition};
        use serde_json::json;

        const CARD: &str = "C003";

        fn opening(family: u8) -> Game {
            let mut game = draft(CARD, 2);
            let pos = game.cards.hands[0]
                .iter()
                .position(|id| id == CARD)
                .expect("draft deals C003 to seat 0");
            game.cards.hands[0].swap(0, pos);
            game.public.players[0].family = family;
            game.public.work_quota[0] = family;
            game
        }

        fn until_active(game: &mut Game, seat: usize) {
            while game.public.active_player != seat {
                let space = game
                    .legal_spaces()
                    .into_iter()
                    .next()
                    .expect("some filler space stays legal");
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
        }

        fn play_c003(game: &mut Game) -> Transition {
            game.apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            })
            .unwrap()
        }

        #[test]
        fn c003_confirm_grants_extra_placement_and_passes_left() {
            let mut game = opening(3);
            until_active(&mut game, 0);
            let transition = play_c003(&mut game);
            let Transition::Paused(offer) = transition else {
                panic!("C003 should offer its optional extra placement");
            };
            assert!(offer.is_c003_offer());
            assert_eq!(
                offer.headless_default_resolution(),
                Some(PendingResolution::Custom {
                    payload: json!({"confirmed": false}),
                })
            );
            let transition = game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({"confirmed": true}),
                })
                .unwrap();
            assert!(matches!(transition, Transition::Completed));
            assert_eq!(game.public.active_player, 0, "same player places again");
            assert_eq!(game.immediate_extra_worker_player, None);
            assert_eq!(game.public.workers_placed[0], 1);
            assert!(game.cards.hands[1].iter().any(|id| id == CARD));
            assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        }

        #[test]
        fn c003_decline_changes_nothing_and_passes_left() {
            let mut game = opening(3);
            until_active(&mut game, 0);
            let transition = play_c003(&mut game);
            assert!(matches!(transition, Transition::Paused(_)));
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed": false}),
            })
            .unwrap();
            assert_eq!(game.immediate_extra_worker_player, None);
            assert!(game.cards.hands[1].iter().any(|id| id == CARD));
        }

        #[test]
        fn c003_is_not_playable_with_only_one_unplaced_person_before_placement() {
            let mut game = opening(2);
            until_active(&mut game, 0);
            game.public.workers_placed[0] = game.public.work_quota[0] - 1;
            let result = game.apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            });
            assert!(
                result.is_err(),
                "the prerequisite is judged after the current placement consumes its person"
            );
            assert_eq!(game.immediate_extra_worker_player, None);
        }

        #[test]
        fn c003_is_not_playable_without_unplaced_person() {
            let mut game = opening(2);
            until_active(&mut game, 0);
            game.public.workers_placed[0] = game.public.work_quota[0];
            let result = game.apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            });
            assert!(result.is_err(), "C003 requires an unplaced person");
        }
    }

    mod c061_beer_stein_tests {
        // C061 ビールジョッキ (Beer Stein): once after each Bake Bread action the
        // owner may exchange exactly 1 remaining grain for 2 food and 1 bonus point
        // (spec data/bga-card-specs/C061.json, contract data/bga-card-tests/C061.json
        // cases C061-normal / C061-declined / C061-no-grain). These engine-path tests
        // resolve the after-bake offer (confirm vs decline) and pin the no-offer case
        // when no grain remains after baking.
        use crate::engine::action_grant_tests::draft;
        use crate::engine::{Action, Detail};
        use crate::model::{Game, Improvement, RoundCard, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        const CARD: &str = "C061";

        fn game_with(grain: u32) -> Game {
            let mut game = draft(CARD, 2);
            game.public.active_player = 0;
            game.public.players[0].played_cards.push(CARD.to_owned());
            game.public.players[0]
                .improvements
                .push(Improvement::Fireplace2);
            game.public.players[0].supply.grain = grain;
            game.public.players[0].supply.food = 0;
            reveal_grain_utilization(&mut game);
            game
        }

        /// Pin GrainUtilization into the current round's revealed slot by swapping
        /// with the hidden deck, keeping `revealed.len() == round` intact (Grain
        /// Utilization is a stage-1 card, so it replaces the stage-1 slot).
        fn reveal_grain_utilization(game: &mut Game) {
            let slot = game.public.round as usize - 1;
            if game.public.revealed.get(slot) == Some(&RoundCard::GrainUtilization) {
                return;
            }
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|c| *c == RoundCard::GrainUtilization)
            {
                let displaced = game.public.revealed[slot];
                game.hidden_round_deck[pos] = displaced;
                game.public.revealed[slot] = RoundCard::GrainUtilization;
            }
        }

        fn bake_one(game: &mut Game) -> Transition {
            game.apply_with_plans(
                Action {
                    space: Space::GrainUtilization,
                    detail: Detail::Sow {
                        plantings: vec![],
                        bake: 1,
                    },
                },
                None,
                None,
                &crate::harvest::SimpleHarvestDetails,
            )
            .expect("bake bread should succeed")
        }

        #[test]
        fn c061_after_bake_bread_confirm_grants_exchange_and_decline_keeps() {
            // Decline baseline: identical bake, no exchange applied.
            let mut decline = game_with(2);
            let transition = bake_one(&mut decline);
            assert!(
                matches!(transition, Transition::Paused(_)),
                "an affordable after-bake exchange must pause for a decision"
            );
            let pending = decline.pending().expect("C061 pending decision");
            assert!(
                matches!(
                    &pending.kind,
                    PendingKind::AfterBakeBreadOptionalExchange { source_card, .. }
                        if source_card == CARD
                ),
                "pending must be C061's after-bake exchange, got {pending:?}"
            );
            assert_eq!(
                decline
                    .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                        confirmed: false
                    })
                    .unwrap(),
                Transition::Completed
            );
            let d_grain = decline.public.players[0].supply.grain;
            let d_food = decline.public.players[0].supply.food;
            let d_pt = decline.public.players[0].bonus_points;

            // Confirm: same bake plus the exchange.
            let mut confirm = game_with(2);
            assert!(matches!(bake_one(&mut confirm), Transition::Paused(_)));
            assert_eq!(
                confirm
                    .resolve_pending_and_resume(PendingResolution::AfterBakeBreadOptionalExchange {
                        confirmed: true
                    })
                    .unwrap(),
                Transition::Completed
            );
            let c_grain = confirm.public.players[0].supply.grain;
            let c_food = confirm.public.players[0].supply.food;
            let c_pt = confirm.public.players[0].bonus_points;

            // The bake is identical in both runs, so the only difference is the
            // exchange: exactly -1 grain, +2 food, +1 bonus point.
            assert_eq!(c_grain, d_grain - 1, "confirm spends exactly 1 grain");
            assert_eq!(c_food, d_food + 2, "confirm gains 2 food");
            assert_eq!(c_pt, d_pt + 1, "confirm gains 1 bonus point");
            assert_eq!(d_pt, 0, "decline grants no bonus point");
            // Baking one grain from a start of two leaves one grain behind.
            assert_eq!(d_grain, 1);
        }

        #[test]
        fn c061_no_offer_when_no_grain_remains_after_bake() {
            // Start with exactly one grain: the bake consumes it, leaving none to
            // exchange, so no after-bake offer may be raised.
            let mut game = game_with(1);
            let transition = bake_one(&mut game);
            assert_eq!(
                transition,
                Transition::Completed,
                "no grain left => no offer"
            );
            assert!(game.pending().is_none());
            assert_eq!(game.public.players[0].supply.grain, 0);
            assert_eq!(game.public.players[0].bonus_points, 0);
        }
    }
}
