// C168 動物捕り (Animal Catcher) - per-card definition (Issue #3723).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect, in own words (the verbatim transcription lives only in
// the ledger `card_text` column, AGENTS.md #6): each time the owner uses
// the Day Laborer action space, instead of the printed 2 food the owner
// may take 1 sheep, 1 wild boar and 1 cattle from the general supply;
// doing so obliges paying 1 food per remaining harvest (the harvest of
// the current round included, so 6 in rounds 1-4 down to 1 in round 14).
//
// Cost: none on the card itself, 0 printed points, no prerequisite,
// post_play: played_area. Eligibility per ledger/spec: 4 players only,
// encoded as the B152-style `MinimumPlayers(4)` prerequisite guard so the
// registry pool projection keeps the card out of 2- and 3-player deals.
// Spec: data/bga-card-specs/C168.json (review.status needs_resolution;
// the replace-action and remaining-harvests vocabulary gaps recorded
// there are closed by this card's dedicated effect variant).
//
// Sources checked (2026-12-26; AGENTS.md #3 / #3723 ruling check):
// - Primary (in-repo operating authority): ledger row C168 in
//   data/bga-card-base-ledger.csv (`card_text`, cost none, 0 points,
//   eligible_4 only), cross-checked against the Unofficial Compendium
//   v4.1 entry recorded in the spec JSON (effect semantics: instead of
//   2 food take 1 of each animal type and pay 1 food per remaining
//   harvest).
// - Unofficial: BoardGameGeek thread 2571263 "[C168] Animal Catcher's
//   additional food" (2021-01-02, https://boardgamegeek.com/thread/2571263/c168-animal-catchers-additional-food).
//   The affordability question (pay before or after receiving the
//   animals) drew conflicting fan answers, but Grzegorz Kobiela
//   ("Ponton", whose BGG profile lists Lookout Games as publisher)
//   answered "You can pay after receiving the animals." The printed
//   text fixes no timing, so the engine nets the payment at decision
//   resolution (pay the returned printed food plus the
//   per-remaining-harvest amount, then place the animals) — a
//   pay-first order the thread treats as permissible. Cooking a just-
//   gained animal to fund the payment is not modelled, the same
//   boundary as the other optional buy-animal cards (A168/B166).
// - Unofficial (other implementation, comparison only): open-agricola
//   issue #1125 / PR #1136 (2026-10-13) records the reading that only
//   the Day Laborer base gain is replaced while explicit additional
//   food gains on the same use (their E059 case; this engine's E059
//   刃付き櫛) are kept. The after-worker netting below preserves that
//   outcome: additional food granted by the same scan stays in the
//   owner's supply, and only the printed 2 food is returned inside the
//   recorded payment total.
//
// Mechanism: the dedicated `CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals`
// variant, offered by the after-worker scan through the B147
// `after_worker_optional` shape (`handle_after_worker_day_laborer_replace_food_with_animals`
// records `replaced_food + food_per_remaining_harvest * remaining_harvests(round)`
// as the payment into the decision payload; `apply_after_worker_optional_decision`
// pays it and places one animal of each species with the deterministic
// `auto_animal_plan` vocabulary). The offer is made only when the owner
// can pay that total after the printed space reward landed, which is
// exactly the pre-reward affordability of the printed payment; a
// decline (or the headless one-shot default) keeps the printed 2 food
// untouched. Residual engine-wide boundaries, recorded rather than
// silently asserted: the general animal supply stock is not modelled
// (the C165 reading — gains are minted by placement), and the scan
// order against same-use food gains such as E059 follows play order.
//
// Registration: build.rs collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains,
// so C168 reaches the default registry exactly once with no band-file
// entry.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Space};

/// Returns the CardDefinition for C168 動物捕り (Animal Catcher).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C168".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals {
                space: Space::DayLaborer,
                replaced_food: 2,
                animals: vec![Animal::Sheep, Animal::Boar, Animal::Cattle],
                food_per_remaining_harvest: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Pasture, Player, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;
    use std::collections::BTreeMap;

    const ID: &str = "C168";

    fn single_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Three single-cell pastures give the three gained animals legal
    /// homes so the tests observe every animal instead of losing some
    /// to the pet/overflow fallback on an empty farmyard.
    fn three_pastures() -> Vec<Pasture> {
        (0..3)
            .map(|id| Pasture {
                id,
                cells: vec![usize::from(id)],
                animal: None,
                quantity: 0,
            })
            .collect()
    }

    /// Definition parity with the printed card: occupation, no cost,
    /// 0 points, played-area post-play, the MinimumPlayers(4) pool
    /// guard (ledger eligible_2/3 = no, eligible_4 = yes), and the
    /// Day Laborer food-replacement exchange (printed 2 food returned,
    /// 1 sheep + 1 boar + 1 cattle gained, 1 food per remaining harvest
    /// on top).
    #[test]
    fn c168_definition_matches_the_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no cost on the card itself");
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals {
                    space: Space::DayLaborer,
                    replaced_food: 2,
                    animals: vec![Animal::Sheep, Animal::Boar, Animal::Cattle],
                    food_per_remaining_harvest: 1,
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once
    /// into `all_per_card_definitions()`, which `verified_band_c_cards`
    /// chains so C168 reaches the default registry and only the
    /// 4-player deal pool (the MinimumPlayers(4) projection).
    #[test]
    fn c168_is_auto_collected_once_and_registered() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert_eq!(
            verified_band_c_cards()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        for players in [2usize, 3] {
            assert!(
                card_set_for_game(players, true).definition(ID).is_none(),
                "C168 must stay out of the {players}-player pool (ledger eligible_{players} = no)"
            );
        }
        assert!(
            card_set_for_game(4, true).definition(ID).is_some(),
            "C168 must be dealt at 4 players"
        );
        assert!(
            card_set_for_game(4, false).definition(ID).is_none(),
            "C168 must be absent when cards are disabled"
        );
        let registry = crate::registry::build_default_registry().expect("registry builds");
        let registered = registry
            .get_by_external(ID)
            .expect("C168 must stay catalogued in the default registry");
        assert_eq!(registered.to_card_definition(), card_definition());
    }

    /// Drive the after-worker dispatch on `space` in `round` with `food`
    /// in supply and return the paused decision (if any). Mirrors the
    /// B147 test helper over the single-definition set.
    fn c168_after_worker_decision(
        space: Space,
        round: u8,
        food: u32,
    ) -> Option<crate::pending::PendingDecision> {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        let set = single_set();
        let mut p = Player::new(0, 0);
        p.played_cards.push(ID.into());
        p.supply.set(Good::Food, food);
        p.pastures = three_pastures();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
        let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        pending
    }

    fn c168_apply(
        decision: &crate::pending::PendingDecision,
        round: u8,
        food: u32,
        pay: bool,
    ) -> Player {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Food, food);
        p.pastures = three_pastures();
        crate::card_events::apply_after_worker_optional_decision(
            decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            round,
            pay,
        )
        .expect("optional decision resolution applies");
        p
    }

    /// Contract `C168-normal`: using Day Laborer in round 5 (5 remaining
    /// harvests) offers the replacement at an exact total of 2 printed
    /// food replaced + 5 harvest food = 7; accepting with exactly 7
    /// food pays it all and gains 1 sheep, 1 boar and 1 cattle.
    #[test]
    fn c168_normal_replaces_the_printed_food_for_one_animal_of_each_species() {
        let decision = c168_after_worker_decision(Space::DayLaborer, 5, 7)
            .expect("an owner who can pay the exact total is offered the replacement");
        let PendingKind::Custom { payload, .. } = &decision.kind else {
            panic!("C168 offer must be a custom decision");
        };
        assert_eq!(payload["action"], "c168_day_laborer_animals");
        assert_eq!(payload["cost_amount"], 7);
        assert_eq!(payload["remaining_harvests"], 5);
        let p = c168_apply(&decision, 5, 7, true);
        assert_eq!(p.supply.get(Good::Food), 0, "exactly 7 food is paid");
        assert_eq!(p.animal_count(Animal::Sheep), 1);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        assert_eq!(p.animal_count(Animal::Cattle), 1);
    }

    /// Declining keeps the whole food stock and gains no animals: the
    /// printed Day Laborer reward stands.
    #[test]
    fn c168_declined_keeps_the_printed_food_and_gains_no_animals() {
        let decision = c168_after_worker_decision(Space::DayLaborer, 5, 9)
            .expect("an affordable owner pauses on the replacement decision");
        let p = c168_apply(&decision, 5, 9, false);
        assert_eq!(p.supply.get(Good::Food), 9, "decline spends nothing");
        assert_eq!(p.animal_count(Animal::Sheep), 0);
        assert_eq!(p.animal_count(Animal::Boar), 0);
        assert_eq!(p.animal_count(Animal::Cattle), 0);
        // The headless one-shot path declines the optional replacement
        // (B017/B147 precedent), so simulations never spend the food
        // without an explicit decision.
        let resolution = decision
            .kind
            .default_resolution()
            .expect("C168 is on the headless decline list");
        assert!(matches!(resolution, PendingResolution::Custom { .. }));
    }

    /// Without the full total no decision is offered: 6 food in round 5
    /// cannot cover 2 replaced + 5 remaining-harvest food, and any
    /// non-Day-Laborer space never triggers the effect.
    #[test]
    fn c168_not_offered_without_the_full_total_or_on_other_spaces() {
        assert!(
            c168_after_worker_decision(Space::DayLaborer, 5, 6).is_none(),
            "6 food cannot pay the round-5 total of 7"
        );
        assert!(c168_after_worker_decision(Space::Fishing, 5, 20).is_none());
        assert!(c168_after_worker_decision(Space::GrainSeeds, 5, 20).is_none());
    }

    /// The payment scales with the remaining harvests counted
    /// inclusively from the current round (harvest rounds 4/7/9/11/13/14,
    /// the C165 reading): round 1 owes 6 and round 14 owes 1, on top of
    /// the 2 replaced food.
    #[test]
    fn c168_payment_scales_with_remaining_harvests() {
        for (round, total) in [(1u8, 8u32), (4, 8), (7, 7), (9, 6), (11, 5), (13, 4), (14, 3)] {
            let decision = c168_after_worker_decision(Space::DayLaborer, round, total)
                .unwrap_or_else(|| panic!("round {round}: exactly {total} food must be offered"));
            let PendingKind::Custom { payload, .. } = &decision.kind else {
                panic!("round {round}: C168 offer must be a custom decision");
            };
            assert_eq!(
                payload["cost_amount"],
                serde_json::json!(total),
                "round {round}"
            );
            let p = c168_apply(&decision, round, total, true);
            assert_eq!(p.supply.get(Good::Food), 0, "round {round}");
            assert_eq!(
                p.animal_count(Animal::Sheep)
                    + p.animal_count(Animal::Boar)
                    + p.animal_count(Animal::Cattle),
                3,
                "round {round}"
            );
        }
    }

    // ---- Full-game fixture (the B152 scenario shape) ----

    fn plain_card(id: String, kind: CardKind) -> crate::cards::CardDefinition {
        crate::cards::CardDefinition {
            use_limit: None,
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn occ_filler(index: usize) -> String {
        format!("C168_SCEN_OCC_{index}")
    }

    fn min_filler(index: usize) -> String {
        format!("C168_SCEN_MIN_{index}")
    }

    fn game_set() -> CardSet {
        let mut definitions = vec![card_definition()];
        for index in 0..27 {
            definitions.push(plain_card(occ_filler(index), CardKind::Occupation));
        }
        for index in 0..28 {
            definitions.push(plain_card(min_filler(index), CardKind::MinorImprovement));
        }
        let set = CardSet { definitions };
        set.validate(4)
            .expect("the C168 scenario set must validate at 4 players");
        set
    }

    fn game_hands() -> Vec<Vec<String>> {
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        hands[0].push(ID.to_owned());
        for index in 0..6 {
            hands[0].push(occ_filler(index));
        }
        for (seat_offset, hand) in hands.iter_mut().skip(1).enumerate() {
            for offset in 0..7 {
                hand.push(occ_filler(6 + seat_offset * 7 + offset));
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(min_filler(seat * 7 + offset));
            }
        }
        hands
    }

    fn new_game() -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3723,
                additional_action_space_enabled: false,
            },
            game_set(),
            game_hands(),
            0,
        )
        .expect("C168 4-player game setup")
    }

    fn work(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn take_plain(game: &mut Game, seat: usize, action: Action) {
        assert_eq!(game.public.active_player, seat);
        let transition = game
            .apply_with_decisions(action)
            .unwrap_or_else(|err| panic!("seat {seat} must succeed: {err}"));
        assert!(
            matches!(transition, Transition::Completed),
            "seat {seat} must not pause: {transition:?}"
        );
        assert!(!game.has_pending());
    }

    /// Fixture surgery (the B015 shape): three edge-connected fenced
    /// single-cell pastures on cells 3, 4 and 9, so the full-game apply
    /// path's farm invariants hold and each gained animal has a legal home.
    fn seed_three_real_pastures(game: &mut Game) {
        let owner = &mut game.public.players[0];
        for (id, cell) in [(0u8, 3usize), (1, 4), (2, 9)] {
            owner.farm[cell].tile = Tile::Pasture { id };
            owner.pastures.push(Pasture {
                id,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
            owner.fences.extend(crate::model::cell_edges(cell));
        }
    }

    /// Round 1 with C168 played by seat 0, ending in round 2 with seat 0
    /// active (start player 0, nobody took Meeting Place).
    fn game_with_c168_in_play() -> Game {
        let mut game = new_game();
        take_plain(
            &mut game,
            0,
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: ID.to_owned(),
                },
            },
        );
        take_plain(&mut game, 1, work(Space::Forest));
        take_plain(&mut game, 2, work(Space::ClayPit));
        take_plain(&mut game, 3, work(Space::ReedBank));
        take_plain(&mut game, 0, work(Space::GrainSeeds));
        take_plain(&mut game, 1, work(Space::Fishing));
        take_plain(&mut game, 2, work(Space::Grove));
        take_plain(&mut game, 3, work(Space::Hollow));
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        game
    }

    /// Full game, contract `C168-normal`: seat 0 uses Day Laborer in
    /// round 2 (6 remaining harvests). The printed +2 food lands first
    /// (10 -> 12), the C168 offer pauses the chain, and accepting pays
    /// the recorded total of 8 (2 replaced + 6 remaining-harvest food),
    /// netting 4 food with 1 sheep, 1 boar and 1 cattle gained.
    #[test]
    fn c168_full_game_accept_replaces_food_with_three_animals() {
        let mut game = game_with_c168_in_play();
        game.public.players[0].supply.set(Good::Food, 10);
        seed_three_real_pastures(&mut game);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        let Transition::Paused(offer) = &transition else {
            panic!("the C168 owner should be offered the food replacement");
        };
        assert_eq!(offer.player, 0);
        assert!(
            matches!(&offer.kind, PendingKind::Custom { source_card, .. } if source_card == ID),
            "unexpected pending kind {:?}",
            offer.kind
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            12,
            "the printed Day Laborer food lands before the offer"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": true }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            4,
            "round 2 pays 2 replaced + 6 remaining-harvest food"
        );
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// Full game: declining leaves the ordinary Day Laborer placement
    /// untouched (printed food kept, no animals, no payment).
    #[test]
    fn c168_full_game_decline_keeps_the_printed_food() {
        let mut game = game_with_c168_in_play();
        game.public.players[0].supply.set(Good::Food, 10);
        seed_three_real_pastures(&mut game);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert!(
            matches!(transition, Transition::Paused(_)),
            "the C168 owner should be offered the food replacement"
        );
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": false }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.get(Good::Food), 12);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0);
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    /// Full game: with only 5 food before the use (7 after the printed
    /// reward, below the round-2 total of 8) no offer is made and the
    /// Day Laborer placement completes as a plain +2 food.
    #[test]
    fn c168_full_game_without_the_total_completes_as_plain_day_laborer() {
        let mut game = game_with_c168_in_play();
        game.public.players[0].supply.set(Good::Food, 5);
        seed_three_real_pastures(&mut game);

        let transition = game.apply_with_decisions(work(Space::DayLaborer)).unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "no C168 offer without the full total: {transition:?}"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), 7);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }
}
