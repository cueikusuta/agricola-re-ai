// C125 夜間労働者 (Nightworker) - per-card definition (rebuild of PR #951's
// unique intent onto current main).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text):
//   各労働フェイズの開始前、自分のストックにない建設資材の累積スペースに人物1を
//   置くことができる。（その後、スタートプレイヤーからゲームを続ける。）
// Before each work phase, you may place 1 person on an accumulation space of a
// building material that is not in your personal supply; the game then
// continues from the start player.
//
// Cost: none (ledger, spec play.cost). Points: 0.
//
// Timing/mechanism: spec trigger `work_phase_start`, optional (decision owner
// = owner), once_per_round (data/bga-card-specs/C125.json, review.status
// bga_checked). Building materials are wood/clay/reed/stone
// (`card_effect_special_ops::is_building_material`, Official Lookout
// Appendix); "not in your supply" is a personal stock count of 0; the
// placement is made before the phase's regular placements and counts against
// the normal worker quota.
//
// The effect is the passive `PassiveRule::BeforeWorkPhaseWorkerPlacement`
// (src/cards/types.rs). Nothing is stored on the player at play time: the
// engine scans played cards at the work-phase opening
// (`Game::finish_round_opening`, the tail of `Game::start_round`) and creates
// `PendingKind::BeforeWorkPhaseWorkerPlacement { source_card, options }` for
// the first eligible owner in seat order. Resolving
// `PendingResolution::BeforeWorkPhaseWorkerPlacement { space }` with `Some`
// takes the whole accumulation and places one person
// (`commit_worker_placement`); `None` declines and changes nothing. The
// one-shot headless path and the AI decline by default (`default_resolution`,
// B016 convention); a player who wants the placement resolves the offer
// explicitly. The placement is a rules placement, not a regular worker
// action, so after-worker card triggers do not fire on it (level-1 scope of
// the original PR; BGA parity is tracked separately).
// Test contract: data/bga-card-tests/C125.json (C125-normal,
// C125-wood-accumulation, C125-clay-accumulation).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C125 夜間労働者 (Nightworker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C125".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: crate::cards::PassiveRule::BeforeWorkPhaseWorkerPlacement,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards,
        verified_basic_card_set, CardEffect, CardKind, CardSet, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;

    fn c125_set() -> CardSet {
        // The verified 2-player base set satisfies the engine's
        // deck-completeness rule; the per-card definition is pushed so the
        // card is present even if the pool composition changes.
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        set
    }

    fn c125_game(seed: u64) -> Game {
        let set = c125_set();
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("C125 scenario game setup");
        own(&mut game, 0, "C125");
        game
    }

    fn own(game: &mut Game, player: usize, card_id: &str) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != card_id);
        }
        game.cards.undealt.retain(|id| id != card_id);
        game.public.players[player]
            .played_cards
            .push(card_id.to_owned());
    }

    fn offer_options(game: &Game) -> Vec<Space> {
        match &game.pending.as_ref().expect("offer pending").kind {
            PendingKind::BeforeWorkPhaseWorkerPlacement {
                options,
                source_card,
            } => {
                assert_eq!(source_card, "C125");
                options.clone()
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    fn take(game: &mut Game, space: Option<Space>) -> Result<Transition, String> {
        game.resolve_pending_and_resume(PendingResolution::BeforeWorkPhaseWorkerPlacement { space })
    }

    #[test]
    fn c125_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "C125");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::BeforeWorkPhaseWorkerPlacement,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c125_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "C125"));
        assert!(verified_band_c_cards().iter().any(|card| card.id == "C125"));
        assert!(card_set_for_game(2, true).definition("C125").is_some());
        let registry = build_default_registry().expect("default registry must build");
        assert!(registry.card_id("C125").is_some());
    }

    /// Contract C125-normal: playing the card grants nothing right away.
    #[test]
    fn c125_normal_play_has_no_immediate_effect() {
        let mut game = c125_game(1250);
        let before = game.public.players[0].supply.clone();
        assert!(game.pending.is_none(), "no decision at play time");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "C125"),
            "card sits in the played area"
        );
        game.start_round().expect("round 1 start");
        assert_eq!(
            game.public.players[0].supply, before,
            "owning the card grants no goods"
        );
    }

    /// With every material count 0 the offer lists every available building
    /// material accumulation space of the 2-player base board (Forest /
    /// ClayPit / ReedBank) and nothing else.
    #[test]
    fn c125_normal_work_phase_start_offers_placement() {
        let mut game = c125_game(1251);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert_eq!(
            options,
            vec![Space::Forest, Space::ClayPit, Space::ReedBank]
        );
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
    }

    /// Contract C125-wood-accumulation: wood 0 (clay 2, reed 1) makes the
    /// wood accumulation space eligible; taking it grants the whole
    /// accumulation and places one person against the normal quota.
    #[test]
    fn c125_wood_accumulation_places_person_and_takes_accumulation() {
        let mut game = c125_game(1252);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Reed, 1);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert_eq!(options, vec![Space::Forest], "clay/reed held in supply");
        let accumulated = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(accumulated >= 3, "Forest accumulates 3 wood per round");

        let transition = take(&mut game, Some(Space::Forest)).expect("night placement");
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            accumulated,
            "the whole accumulation moves to the owner's supply"
        );
        assert!(game.public.used.contains(&Space::Forest));
        assert_eq!(
            game.public.space_occupants.get(&Space::Forest).copied(),
            Some(1)
        );
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(
            game.public.active_player, 0,
            "the game continues from the start player"
        );
        game.validate().expect("valid state after night placement");
    }

    /// Contract C125-clay-accumulation: clay 0 (wood 3, reed 1) makes the
    /// clay accumulation space the eligible option.
    #[test]
    fn c125_clay_accumulation_places_person_and_takes_accumulation() {
        let mut game = c125_game(1253);
        game.public.players[0].supply.set(Good::Wood, 3);
        game.public.players[0].supply.set(Good::Reed, 1);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert_eq!(options, vec![Space::ClayPit], "wood/reed held in supply");
        let accumulated = game
            .public
            .accumulations
            .get(&Space::ClayPit)
            .copied()
            .unwrap_or(0);

        take(&mut game, Some(Space::ClayPit)).expect("night placement");
        assert_eq!(game.public.players[0].supply.get(Good::Clay), accumulated);
        assert!(game.public.used.contains(&Space::ClayPit));
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Holding at least 1 of every building material removes every option, so
    /// no offer is created.
    #[test]
    fn c125_no_offer_when_every_material_is_in_supply() {
        let mut game = c125_game(1254);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Reed, 1);
        game.public.players[0].supply.set(Good::Stone, 1);
        game.start_round().expect("round 1 start");
        assert!(
            game.pending.is_none(),
            "no material is absent from the supply, so no offer"
        );
    }

    /// Holding 1 wood only removes the wood spaces; clay and reed stay
    /// offered.
    #[test]
    fn c125_supply_filter_excludes_held_materials() {
        let mut game = c125_game(1255);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert_eq!(options, vec![Space::ClayPit, Space::ReedBank]);
    }

    /// Even with 0 food the food accumulations (Fishing) are not building
    /// materials and must not appear; an explicit choice of one is rejected.
    #[test]
    fn c125_food_accumulation_spaces_are_never_offered() {
        let mut game = c125_game(1256);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert!(!options.contains(&Space::Fishing));
        assert!(take(&mut game, Some(Space::Fishing)).is_err());
        assert!(
            game.pending.is_some(),
            "rejected resolution keeps the offer"
        );
    }

    /// The quarries are stone accumulations but only exist once their round
    /// cards are revealed; unrevealed spaces are never offered.
    #[test]
    fn c125_unrevealed_round_spaces_are_not_offered() {
        let mut game = c125_game(1257);
        game.start_round().expect("round 1 start");
        let options = offer_options(&game);
        assert!(!options.contains(&Space::WesternQuarry));
        assert!(!options.contains(&Space::EasternQuarry));
    }

    /// Declining the printed "may" is legal and changes nothing; the
    /// accumulation stays on the space.
    #[test]
    fn c125_decline_changes_nothing() {
        let mut game = c125_game(1258);
        game.start_round().expect("round 1 start");
        let accumulated = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        let transition = take(&mut game, None).expect("decline is legal");
        assert!(matches!(transition, Transition::Completed));
        assert!(game.pending.is_none());
        assert_eq!(game.public.workers_placed[0], 0, "no person placed");
        assert!(!game.public.used.contains(&Space::Forest));
        assert_eq!(
            game.public.accumulations.get(&Space::Forest).copied(),
            Some(accumulated),
            "the accumulation stays on the space"
        );
    }

    /// The night placement consumes the normal worker quota: the owner's
    /// second (and last, family 2) person still goes to a regular space.
    #[test]
    fn c125_placement_counts_against_the_worker_quota() {
        let mut game = c125_game(1259);
        game.public.start_player = 0;
        game.start_round().expect("round 1 start");
        take(&mut game, Some(Space::Forest)).expect("night placement");
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("regular placement after the night placement");
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(game.public.workers_placed[0], game.public.work_quota[0]);
    }

    /// The optional placement is offered again at every later work-phase
    /// start after a decline, and accepting later still works.
    #[test]
    fn c125_offer_repeats_at_every_work_phase_start() {
        let mut game = c125_game(1260);
        game.start_round().expect("round 1 start");
        take(&mut game, None).expect("decline round 1 offer");
        game.start_round().expect("round 2 start");
        assert!(
            game.pending.is_some(),
            "the optional placement is offered again each round"
        );
        take(&mut game, Some(Space::Forest)).expect("night placement round 2");
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Without an owner the engine creates no offer.
    #[test]
    fn c125_no_offer_without_the_card() {
        let set = c125_set();
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 1261,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("C125 scenario game setup");
        game.start_round().expect("round 1 start");
        assert!(game.pending.is_none(), "no owner, no offer");
    }

    /// A resolution naming a space outside the offered options is rejected
    /// and the offer stays resolvable.
    #[test]
    fn c125_resolution_must_reference_an_offered_space() {
        let mut game = c125_game(1262);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Reed, 1);
        game.start_round().expect("round 1 start");
        assert_eq!(offer_options(&game), vec![Space::Forest]);
        assert!(
            take(&mut game, Some(Space::ClayPit)).is_err(),
            "a space outside the offered options is rejected"
        );
        assert!(game.pending.is_some(), "the offer stays resolvable");
    }

    /// Defensive edge: a zero accumulation grants no goods but still places
    /// the person. The pending is driven by hand so the state hash stamp
    /// matches the zeroed accumulation.
    #[test]
    fn c125_zero_accumulation_grants_no_goods_but_places_the_person() {
        let mut game = c125_game(1263);
        game.start_round().expect("round 1 start");
        game.pending = None;
        game.public.accumulations.insert(Space::Forest, 0);
        let hash = game.state_hash();
        game.pending = Some(PendingDecision::new(
            0,
            0,
            PendingKind::BeforeWorkPhaseWorkerPlacement {
                source_card: "C125".to_string(),
                options: vec![Space::Forest],
            },
            hash,
            serde_json::json!({ "type": "before_work_phase_placement", "owner": 0 }),
        ));
        take(&mut game, Some(Space::Forest)).expect("placement with empty accumulation");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            0,
            "nothing accumulated"
        );
        assert_eq!(game.public.workers_placed[0], 1, "the person still places");
    }
}
