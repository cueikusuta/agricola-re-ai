//! Verified only: the 2-player built-in A/B pack must play and replay end-to-end.
use agricola_re_ai::cards::{
    card_definition, card_set_for_game, verified_basic_card_set, CardKind,
};
use agricola_re_ai::evaluation::EvaluationPolicy;
use agricola_re_ai::policy::{play_to_end, SimpleDetails};
use agricola_re_ai::{Config, Game};

#[test]
fn verified_pool_has_fourteen_unique_occupations_and_minors() {
    let set = verified_basic_card_set(2).unwrap();
    // PR #385 added A118/C066; review fix (e) removed A145 (3+ players only).
    // After merge with main (PR #393 etc.), additional cards are included:
    // C141, A050, D061, C083, C147, A109, etc.
    // StartRoundGainIf* wave (B114/A157/A049/C067): B114/A049/C067 join the
    // preset (41 -> 44); A157 is 4 players only and stays out.
    // D054 マスの池 joins from main (+1 minor: 44 -> 45).
    // D026 大工の敷地 / E024 野心 add 2 more minors: 45 + 2 = 47 total.
    // C013 Wood Slide Hammer (PR #487 merge) adds 1 more minor: 47 -> 48 total.
    // Renovation follow-up (D081/B016/A037) joins via
    // verified_round_and_harvest_cards: 48 -> 51 total (minors +3).
    // PR #472 merge: A025/A026 (minors) + A085/A087 (occupations) join via
    // verified_passive_cards: 51 -> 55 total (minors +2, occupations +2).
    // (Union of both sides' intentional pool changes; counts re-measured
    // on the merge tree below.)
    // PR #671 (t_5d2f85c5): A040/B030/B038 (minors +3) + B100 (occupation +1): 55 -> 59 total.
    // #2161 removes the 3+ C141 occupation from the 2p preset: 59 -> 58.
    assert_eq!(set.definitions.len(), 58);
    assert_eq!(
        set.definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .count(),
        21
    );
    assert_eq!(
        set.definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .count(),
        37
    );
    assert!(verified_basic_card_set(3).is_err());
}

#[test]
fn c141_is_three_plus_in_both_pool_paths() {
    let card = card_definition("C141").expect("the catalog keeps C141");
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("C141")
        .is_none());
    assert!(card_set_for_game(2, true).definition("C141").is_none());
    for players in [3, 4] {
        let preset = card_set_for_game(players, true);
        let dealt = preset
            .definition("C141")
            .expect("C141 must remain eligible");
        assert_eq!(dealt.kind, CardKind::Occupation);
        assert!(dealt
            .effects
            .contains(&agricola_re_ai::cards::CardEffect::AfterAnyWorkerGain {
                space: agricola_re_ai::model::Space::SheepMarket,
                good: agricola_re_ai::model::Good::Grain,
                amount: 1,
            }));
        assert_eq!(dealt.points, card.points);
        assert_eq!(dealt.cost, card.cost);
    }
}

#[test]
fn fixed_seed_cards_complete_and_preserve_hashes_and_hidden_hands() {
    for seed in [22, 49] {
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: seed % 2 == 0,
        };
        let set = verified_basic_card_set(2).unwrap();
        let mut game = Game::with_cards(config.clone(), set.clone()).unwrap();
        let human = game.observation(0).unwrap();
        assert_eq!(human.hand, game.cards.hands[0]);
        assert_eq!(human.hand_counts, vec![14, 14]);
        assert!(human
            .hand
            .iter()
            .all(|id| !game.cards.hands[1].contains(id)));
        let observed_json = serde_json::to_value(human).unwrap();
        assert!(observed_json.get("hands").is_none());
        assert!(observed_json.get("undealt").is_none());
        play_to_end(&mut game, &EvaluationPolicy, &SimpleDetails).unwrap();
        assert!(game.public.finished, "seed {seed}");
        assert_eq!(game.public.round, 14);
        game.validate().unwrap();
        let replay = Game::replay_with_cards(config, set, &game.log.events).unwrap();
        assert_eq!(replay.state_hash(), game.state_hash());
        let saved = game.save_json().unwrap();
        let restored = Game::load_json(&saved).unwrap();
        assert_eq!(restored.state_hash(), game.state_hash());
    }
}

#[test]
fn harvest_preview_includes_conditional_card_rewards_without_committing() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space;
    use std::collections::BTreeSet;

    // B062 awards food when a worker chooses Grain Seeds after Farmland
    // has already been occupied. A harvest preview must show that food.
    let (mut game, owner) = (0..32)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            let game = Game::with_cards(config, verified_basic_card_set(2).unwrap()).ok()?;
            let owner = game
                .cards
                .hands
                .iter()
                .position(|hand| hand.iter().any(|id| id == "B062"))?;
            Some((game, owner))
        })
        .expect("B062 should be dealt in at least one fixed seed");

    game.cards.hands[owner].retain(|id| id != "B062");
    game.public.players[owner].played_cards.push("B062".into());
    game.public.round = 4;
    game.public.active_player = owner;
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[owner] -= 1;

    let before = game.state_hash();
    let original_food = game.public.players[owner].supply.food;
    let preview = game
        .preview_harvest(
            &Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            },
            None,
        )
        .unwrap();
    assert_eq!(preview.players[owner].supply.food, original_food + 3);
    assert_eq!(game.state_hash(), before, "preview must not commit");
}
