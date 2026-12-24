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
        CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PassiveRule,
        PostPlayDestination,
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

    /// DIAGNOSTIC (temporary): nextest only replays the captured stdout of
    /// failing tests, so a panic-time marker surfaces the failing test id as a
    /// check annotation while the Actions log body stays unreadable here.
    struct FailMarker(&'static str);
    impl Drop for FailMarker {
        fn drop(&mut self) {
            if std::thread::panicking() {
                println!("::error title=b075-unit-fail::{}", self.0);
            }
        }
    }

    /// DIAGNOSTIC (temporary): relay the panic message itself as a check
    /// annotation, because the Actions job log body cannot be read here.
    fn capture_panics() {
        std::panic::set_hook(Box::new(|info| {
            let text = if let Some(message) = info.payload().downcast_ref::<String>() {
                message.clone()
            } else if let Some(message) = info.payload().downcast_ref::<&str>() {
                (*message).to_owned()
            } else {
                "non-string panic payload".to_owned()
            };
            let location = info
                .location()
                .map(|site| format!("{}:{}", site.file(), site.line()))
                .unwrap_or_else(|| "unknown".to_owned());
            println!("::error title=b075-panic::{location} :: {text}");
        }));
    }

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, 1 clay cost, occupation-1 prerequisite,
    /// 0 printed points, played_area post-play, and the mandatory wood-1
    /// credit before improvement costs.
    #[test]
    fn b075_definition_matches_the_printed_card() {
        let _marker = FailMarker("b075_definition_matches_the_printed_card");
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
        let _marker = FailMarker("b075_is_auto_collected_once_and_registered");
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

    /// Effect-less card so a scenario deck holds nothing but the cards under
    /// test: no other definition can grant wood or change an improvement's
    /// cost.
    fn filler(id: &str, kind: CardKind, cost: Vec<(Good, u32)>) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost,
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn take(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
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

    fn play_minor(card_id: &str) -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: card_id.to_owned(),
            },
        }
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

    /// Two-seat scenario deck: B075 in `b075_seat`'s hand, a free occupation
    /// at both seats, a free and a 1-wood minor improvement for seat 0, and
    /// effect-less fillers for every other slot. Both seats hold the seven
    /// occupations and seven minor improvements a starting hand requires, and
    /// seat 0 is the starting player.
    fn scenario_game(b075_seat: usize) -> Game {
        let mut definitions = vec![
            card_definition(),
            filler(
                "M_WOOD1",
                CardKind::MinorImprovement,
                vec![(Good::Wood, 1)],
            ),
            filler("M_FREE", CardKind::MinorImprovement, vec![]),
            filler("O_FREE", CardKind::Occupation, vec![]),
            filler("O_FREE2", CardKind::Occupation, vec![]),
        ];
        for index in 0..11 {
            let id = format!("M_FILL_{index}");
            definitions.push(filler(&id, CardKind::MinorImprovement, vec![]));
        }
        for index in 0..13 {
            let id = format!("O_FILL_{index}");
            definitions.push(filler(&id, CardKind::Occupation, vec![]));
        }
        let mut seat0 = vec!["M_WOOD1".to_owned(), "M_FREE".to_owned()];
        let mut seat1: Vec<String> = Vec::new();
        if b075_seat == 0 {
            seat0.push(ID.to_owned());
            for index in 0..4 {
                seat0.push(format!("M_FILL_{index}"));
            }
            for index in 4..11 {
                seat1.push(format!("M_FILL_{index}"));
            }
        } else {
            seat1.push(ID.to_owned());
            for index in 0..5 {
                seat0.push(format!("M_FILL_{index}"));
            }
            for index in 5..11 {
                seat1.push(format!("M_FILL_{index}"));
            }
        }
        seat0.push("O_FREE".to_owned());
        for index in 0..6 {
            seat0.push(format!("O_FILL_{index}"));
        }
        seat1.push("O_FREE2".to_owned());
        for index in 6..12 {
            seat1.push(format!("O_FILL_{index}"));
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            vec![seat0, seat1],
            0,
        )
        .expect("B075 scenario game")
    }

    /// Swap an unrevealed round card into the revealed window without
    /// duplicating it in the hidden deck (the band-test helper): the revealed
    /// window only ever grows, so the swapped space stays on the board.
    fn reveal_round_card(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        let deck = &game.hidden_round_deck;
        let found = deck.iter().position(|&held| held == card);
        if let Some(position) = found {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = card;
            game.hidden_round_deck[position] = displaced;
        }
    }

    /// Apply a scenario action that must be legal.
    fn act(game: &mut Game, action: &Action) {
        game.apply(action.clone())
            .unwrap_or_else(|error| panic!("scenario action failed: {error}"));
    }

    /// Play one effect-less turn for whichever seat is to move.
    fn fill_turn(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a filler action space");
        act(game, &take(space));
    }

    /// Stop at `seat`'s next turn where `space` is legal, playing effect-less
    /// turns for every seat in between.
    fn wait_for_seat(game: &mut Game, seat: usize, space: Space) {
        for _ in 0..16 {
            if game.public.active_player == seat && game.legal_spaces().contains(&space) {
                return;
            }
            fill_turn(game);
        }
        panic!("seat {seat} never reached a turn with {space:?} available");
    }

    /// Play `action` on `seat`'s next turn where its action space is legal.
    fn seat_turn(game: &mut Game, seat: usize, action: &Action) {
        wait_for_seat(game, seat, action.space);
        act(game, action);
    }

    /// `B075-play-minor`: the printed occupation-1 prerequisite guards the
    /// play, the Workshop never credits its own play, and afterwards every
    /// minor improvement is paid from the 1 wood credited beforehand — the
    /// 1-wood minor is playable from a raw wood stock of 0, and a free minor
    /// leaves the credited wood in the supply. Without the Workshop the
    /// identical 0-wood play fails closed and changes nothing.
    #[test]
    fn b075_play_minor_credits_wood_before_paying_the_cost() {
        let _marker = FailMarker("b075_play_minor_credits_wood_before_paying_the_cost");
        capture_panics();
        let mut game = scenario_game(0);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Wood, 0);

        let before = game.save_json().expect("scenario save");
        let blocked = game.apply(play_minor(ID));
        assert!(
            blocked.is_err(),
            "B075 requires at least one played occupation"
        );
        let rejected = game.save_json().expect("scenario save");
        assert_eq!(rejected, before, "a rejected play changes nothing");

        seat_turn(&mut game, 0, &play_occupation("O_FREE"));
        seat_turn(&mut game, 0, &play_minor(ID));
        let played = game.public.players[0].played_cards.clone();
        assert!(played.iter().any(|id| id == ID), "B075 stays played");
        let clay = game.public.players[0].supply.clay;
        assert_eq!(clay, 0, "the printed 1 clay is paid at play");
        let own_play_wood = game.public.players[0].supply.wood;
        assert_eq!(own_play_wood, 0, "its own play credits no wood");

        seat_turn(&mut game, 0, &play_minor("M_WOOD1"));
        let played = game.public.players[0].played_cards.clone();
        assert!(
            played.iter().any(|id| id == "M_WOOD1"),
            "the credited wood must fund the 1-wood minor"
        );
        let wood = game.public.players[0].supply.wood;
        assert_eq!(wood, 0, "the credited wood paid the printed wood");
        let opponent_wood = game.public.players[1].supply.wood;
        assert_eq!(opponent_wood, 0, "only the owner is credited");

        // A free minor improvement commits the credit without spending it.
        seat_turn(&mut game, 0, &play_minor("M_FREE"));
        let wood = game.public.players[0].supply.wood;
        assert_eq!(wood, 1, "a free minor keeps the credited wood");

        let saved = game.save_json().expect("scenario save");
        let loaded = Game::load_json(&saved).expect("scenario load");
        let roundtrip = loaded.save_json().expect("scenario save");
        assert_eq!(roundtrip, saved, "save/load keeps the played Workshop");

        // Control: without the Workshop the same 0-wood play fails closed.
        let mut control = scenario_game(1);
        seat_turn(&mut control, 0, &play_occupation("O_FREE"));
        wait_for_seat(&mut control, 0, Space::MeetingPlace);
        control.public.players[0].supply.set(Good::Wood, 0);
        let before = control.save_json().expect("scenario save");
        let refused = control.apply(play_minor("M_WOOD1"));
        assert!(refused.is_err(), "1 wood is still required without B075");
        let unchanged = control.save_json().expect("scenario save");
        assert_eq!(unchanged, before, "a refused play changes nothing");
    }

    /// `B075-build-major`: building a major improvement credits the owner 1
    /// wood beforehand as well, so the Well (1 wood + 3 stone) is buildable
    /// from a raw wood stock of 0. The single credit is applied exactly once
    /// (one raw wood plus the credit pays the printed wood and leaves 1
    /// wood), and a buyer without the Workshop — including a buyer facing
    /// only the opponent's copy — cannot pay the printed wood at all.
    #[test]
    fn b075_build_major_credits_wood_before_paying_the_cost() {
        let _marker = FailMarker("b075_build_major_credits_wood_before_paying_the_cost");
        capture_panics();
        let mut game = scenario_game(0);
        reveal_round_card(&mut game, RoundCard::MajorImprovement);
        game.public.players[0].supply.set(Good::Clay, 1);
        seat_turn(&mut game, 0, &play_occupation("O_FREE"));
        seat_turn(&mut game, 0, &play_minor(ID));
        wait_for_seat(&mut game, 0, Space::MajorImprovement);

        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Stone, 3);
        let hash_before = game.state_hash();
        act(&mut game, &buy_well());
        let well = game.public.players[0].improvements.clone();
        assert!(well.contains(&Improvement::Well), "the Well is built");
        let wood = game.public.players[0].supply.wood;
        assert_eq!(wood, 0, "the credited wood paid the printed wood");
        let stone = game.public.players[0].supply.stone;
        assert_eq!(stone, 0, "the printed 3 stone are paid");
        assert_ne!(game.state_hash(), hash_before, "the build changes state");
        let saved = game.save_json().expect("scenario save");
        let loaded = Game::load_json(&saved).expect("scenario load");
        let roundtrip = loaded.save_json().expect("scenario save");
        assert_eq!(roundtrip, saved, "save/load keeps the built Well");

        // One raw wood plus one credited wood pays 1 wood: 1 wood remains.
        let mut twice = scenario_game(0);
        reveal_round_card(&mut twice, RoundCard::MajorImprovement);
        twice.public.players[0].supply.set(Good::Clay, 1);
        seat_turn(&mut twice, 0, &play_occupation("O_FREE"));
        seat_turn(&mut twice, 0, &play_minor(ID));
        wait_for_seat(&mut twice, 0, Space::MajorImprovement);
        twice.public.players[0].supply.set(Good::Wood, 1);
        twice.public.players[0].supply.set(Good::Stone, 3);
        act(&mut twice, &buy_well());
        let wood = twice.public.players[0].supply.wood;
        assert_eq!(wood, 1, "the credit is granted once per build");

        // No Workshop for the buyer: 0 wood plus 3 stone cannot pay 1 wood.
        let mut without = scenario_game(1);
        reveal_round_card(&mut without, RoundCard::MajorImprovement);
        seat_turn(&mut without, 0, &play_occupation("O_FREE"));
        wait_for_seat(&mut without, 0, Space::MajorImprovement);
        without.public.players[0].supply.set(Good::Wood, 0);
        without.public.players[0].supply.set(Good::Stone, 3);
        let before = without.save_json().expect("scenario save");
        let refused = without.apply(buy_well());
        assert!(refused.is_err(), "1 wood is still required without B075");
        let unchanged = without.save_json().expect("scenario save");
        assert_eq!(unchanged, before, "a refused build changes nothing");

        // The opponent's Workshop never credits the buyer.
        let mut opponent = scenario_game(1);
        reveal_round_card(&mut opponent, RoundCard::MajorImprovement);
        opponent.public.players[1].supply.set(Good::Clay, 1);
        seat_turn(&mut opponent, 1, &play_occupation("O_FREE2"));
        seat_turn(&mut opponent, 1, &play_minor(ID));
        let rival = opponent.public.players[1].played_cards.clone();
        assert!(rival.iter().any(|id| id == ID), "seat 1 owns the Workshop");
        wait_for_seat(&mut opponent, 0, Space::MajorImprovement);
        opponent.public.players[0].supply.set(Good::Wood, 0);
        opponent.public.players[0].supply.set(Good::Stone, 3);
        let before = opponent.save_json().expect("scenario save");
        let refused = opponent.apply(buy_well());
        assert!(
            refused.is_err(),
            "the opponent's Workshop must not credit the buyer"
        );
        let unchanged = opponent.save_json().expect("scenario save");
        assert_eq!(unchanged, before, "a refused build changes nothing");
    }
}
