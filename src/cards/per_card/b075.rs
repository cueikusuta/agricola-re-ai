// B075 木工作業場 (Wood Workshop) - per-card definition (Issue #3227).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「小さい進歩を出すか大きい進歩を建設するたびに、その前に木材1を得る。」
// ("Each time you play a minor improvement or build a major improvement, gain
// 1 wood beforehand.")
//
// Cost: 1 clay (ledger `cost = clay:1`, spec `play.cost = [{"good": "clay",
// "amount": 1}]`), prerequisite: at least 1 occupation (ledger
// `prerequisite = 職業1`, spec `play.prerequisites = [{"predicate":
// "occupation_count", "params": {"min": 1}}]`), 0 printed points, and
// `post_play.destination = played_area` (docs/rule-decisions.md 2026-12-04
// B075 correction from left_neighbor_hand; Compendium v4.1 / BGA wiki
// ?p=3182).
//
// Vocabulary: the entire effect rides existing vocabulary, so no new
// CardEffect/PassiveRule variant or engine mechanism is needed —
// `CardEffect::Prerequisite(CardRequirement::MinimumOccupations(1))` guards
// the play and `CardEffect::Passive(PassiveRule::BeforeImprovementCostGain {
// good: Wood, amount: 1 })` is projected by
// `crate::cards::play_cost::payer_before_improvement_cost` before the cost of
// a minor improvement play or a major improvement build is paid. The credit
// is mandatory, owner-only, applies to every later improvement commitment,
// and never credits the Workshop's own play (it is not in `played_cards` yet).
//
// Spec: data/bga-card-specs/B075.json (review.status `bga_checked`,
// unresolved_fields [], trigger `before_play_improvement`, step
// `gain_resource` wood 1, frequency `every_use`, optional false).
// Test contract: data/bga-card-tests/B075.json (`B075-play-minor`,
// `B075-build-major`).
//
// Moved from src/cards/band_b.rs (`verified_band_b_cards`) into this file per
// Issue #3227's one-card-one-file rule: a second id literal there would be a
// duplicate definition site that scripts/audit_card_reachability.py --check
// rejects. Registered through build.rs's per-card collector:
// `verified_band_a_cards` appends `all_per_card_definitions()`, so B075 keeps
// reaching the default registry and 2-4 player deal pools without any
// band-file entry.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for B075 木工作業場 (Wood Workshop).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B075".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::Passive {
                rule: PassiveRule::BeforeImprovementCostGain {
                    good: Good::Wood,
                    amount: 1,
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_b_cards,
        CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail, PurchaseMode};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space};
    use crate::registry::build_default_registry;

    use super::card_definition;

    const ID: &str = "B075";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B075.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B075.json"
    ));

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, 1 clay cost, occupation-1 prerequisite,
    /// 0 printed points, played_area post-play, and the mandatory wood-1
    /// credit before improvement costs.
    #[test]
    fn b075_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B075 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B075-play-minor");
        assert_eq!(contract["cases"][1]["id"], "B075-build-major");
        assert_eq!(
            contract["cases"][0]["expected"]["wood_delta"],
            serde_json::json!(1)
        );
        assert_eq!(
            contract["cases"][1]["expected"]["wood_delta"],
            serde_json::json!(1)
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B075 spec JSON");
        assert_eq!(spec["identity"]["name_ja"], "木工作業場");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([{"good": "clay", "amount": 1}]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"min": 1}}])
        );
        assert_eq!(spec["play"]["printed_points"], serde_json::json!(0));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "before_play_improvement");
        assert_eq!(effect["optional"], serde_json::json!(false));
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({"good": "wood", "amount": 1})
        );

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::Passive {
                    rule: PassiveRule::BeforeImprovementCostGain {
                        good: Good::Wood,
                        amount: 1,
                    },
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B075 keeps reaching the default registry and every 2-4 player deal
    /// pool. The band-B pool chains no per-card definitions, so no band
    /// collector may re-define B075 (a second site would be a duplicate the
    /// reachability audit rejects).
    #[test]
    fn b075_is_auto_collected_once_and_registered() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B075 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards must not re-define B075"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B075 must be dealt at {players} players"
            );
            assert!(
                card_set_for_game(players, false).definition(ID).is_none(),
                "B075 must be absent when cards are disabled"
            );
        }
        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("B075 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    /// Two-player game with the requested cards pinned in seat 0's hand,
    /// mirroring the proven `tests/b075_wood_workshop.rs` scenario setup
    /// (7 occupations + 7 minor improvements per seat, seat 0 active).
    fn b075_game(extra_hand0: &[&str]) -> Game {
        let set = card_set_for_game(2, true);
        let mut hand0: Vec<String> = extra_hand0.iter().map(|id| (*id).to_owned()).collect();
        let mut hand1: Vec<String> = Vec::new();
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut rest: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            rest.retain(|id| !extra_hand0.contains(&id.as_str()));
            let pinned = extra_hand0
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand0.extend(rest.drain(..).take(7 - pinned));
            hand1.extend(rest.into_iter().take(7));
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B075 scenario game setup")
    }

    fn probe(name: &str, body: impl FnOnce()) {
        if let Err(err) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
            let msg = err
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| err.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_else(|| "unknown panic".to_owned());
            eprintln!("::error title=B075 probe::{name}: {msg}");
            panic!("{name} failed: {msg}");
        }
    }

    fn play_minor(card_id: &str) -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn play_occupation(card_id: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    /// Place B075 directly in `seat`'s played area while preserving the
    /// one-zone-per-card invariant (B075 has 0 points and no passive state
    /// mutation, so pushing the id is equivalent to the scenario helper).
    fn place_b075(game: &mut Game, seat: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id.as_str() != ID);
        }
        game.cards.undealt.retain(|id| id.as_str() != ID);
        game.public.players[seat].played_cards.push(ID.to_owned());
    }

    fn major_game(credit_owner: Option<usize>) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("B075 major scenario setup");
        game.public.active_player = 0;
        game.public.start_player = 0;
        while game.public.revealed.len() < 4 {
            let next = game.hidden_round_deck.remove(0);
            game.public.revealed.push(next);
        }
        game.public.round = 4;
        // Mirror the scenario harness: swap the Major Improvement round card
        // into the revealed slot without duplicating it in the hidden deck.
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == RoundCard::MajorImprovement)
        {
            let swapped = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::MajorImprovement;
            game.hidden_round_deck[pos] = swapped;
        }
        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Stone, 3);
        if let Some(seat) = credit_owner {
            place_b075(&mut game, seat);
        }
        game
    }

    fn buy_well() -> Action {
        Action {
            space: Space::MajorImprovement,
            detail: Detail::BuyWithMode {
                improvement: Improvement::Well,
                instant_baking: vec![],
                mode: PurchaseMode::Pay,
            },
        }
    }

    /// `B075-play-minor`: the printed occupation-1 prerequisite guards the
    /// play; after B075 itself is played (paying 1 clay, crediting no wood for
    /// itself), each later minor improvement's wood cost is paid from the 1
    /// wood credited beforehand — B062 costs 1 wood and is payable from a
    /// raw stock of 0. Without B075 the identical play fails closed.
    #[test]
    fn b075_play_minor_credits_wood_before_paying_the_cost() {
        probe("b075_minor_play", || {
        let mut game = b075_game(&[ID, "B062", "A085"]);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Wood, 0);
        let initial = game.save_json().unwrap();

        // No occupation yet: the printed prerequisite still blocks B075.
        assert!(
            game.apply(play_minor(ID)).is_err(),
            "B075 requires at least one played occupation"
        );
        assert_eq!(game.save_json().unwrap(), initial);

        // Play A085 (cost 0 occupation) from Lessons to satisfy the prereq.
        game.apply(play_occupation("A085"))
            .expect("play A085 from Lessons");
        for space in [Space::Fishing, Space::ClayPit, Space::ReedBank] {
            game.apply(work(space)).expect("complete round 1");
        }
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Wood, 0);

        game.apply(play_minor(ID)).expect("play B075");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "Workshop must not credit its own play"
        );
        for space in [Space::Fishing, Space::ClayPit, Space::ReedBank] {
            game.apply(work(space)).expect("complete round 2");
        }
        game.public.players[0].supply.set(Good::Wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 1, "1 clay paid for B075");

        // B062 costs 1 wood: the credit before the improvement cost pays it.
        game.apply(play_minor("B062"))
            .expect("B075's credited wood must fund B062");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == "B062"));
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[1].supply.wood, 0);
        let saved = game.save_json().unwrap();
        assert_eq!(
            Game::load_json(&saved).unwrap().save_json().unwrap(),
            saved,
            "save/load roundtrip preserves the played Workshop"
        );

        // Control: without B075 the same 0-wood stock cannot pay for B062.
        let mut control = b075_game(&["B062", "A085"]);
        control
            .apply(play_occupation("A085"))
            .expect("play A085 from Lessons");
        for space in [Space::Fishing, Space::ClayPit, Space::ReedBank] {
            control.apply(work(space)).expect("complete round 1");
        }
        control.public.players[0].supply.set(Good::Wood, 0);
        let before = control.save_json().unwrap();
        assert!(
            control.apply(play_minor("B062")).is_err(),
            "1 wood is still required without B075"
        );
        assert_eq!(control.save_json().unwrap(), before);
    }

    /// `B075-build-major`: building a major improvement also credits 1 wood
    /// beforehand. Well costs 1 wood + 3 stone; with the credit, 0 wood and
    /// 3 stone suffice, and the credit is paid exactly once (1 raw wood +
    /// 1 credited wood leaves 1 wood, not 2). Without B075 or with B075 owned
    /// by the opponent, the purchase is refused.
    #[test]
    fn b075_build_major_credits_wood_before_paying_the_cost() {
        probe("b075_major_build", || {
        let mut game = major_game(Some(0));
        let hash_before = game.state_hash();
        game.apply(buy_well())
            .expect("B075's credited wood must fund the Well");
        assert!(game.public.players[0].improvements.contains(&Improvement::Well));
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[1].supply.wood, 0);
        assert_ne!(game.state_hash(), hash_before);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);

        // Two raw wood + one credit pays 1 wood, leaving exactly 1 wood: the
        // credit is granted once per build, not once per played Workshop.
        let mut twice = major_game(Some(0));
        twice.public.players[0].supply.set(Good::Wood, 1);
        twice.apply(buy_well()).expect("Well is affordable");
        assert_eq!(
            twice.public.players[0].supply.wood, 1,
            "the single wood credit is applied exactly once"
        );

        // No Workshop for the buyer: 0 wood + 3 stone cannot pay 1 wood.
        let mut without = major_game(None);
        let before = without.save_json().unwrap();
        assert!(without.apply(buy_well()).is_err());
        assert_eq!(without.save_json().unwrap(), before);

        // Opponent's Workshop does not credit the buyer.
        let mut opponent = major_game(Some(1));
        let before = opponent.save_json().unwrap();
        assert!(opponent.apply(buy_well()).is_err());
        assert_eq!(opponent.save_json().unwrap(), before);
        });
    }
}
