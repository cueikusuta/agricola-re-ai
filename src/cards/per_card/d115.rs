// D115 飼い葉の栽培人 (Fodder Planter) - per-card definition (Issue #3254 / PR #3304).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D115 `card_text`, primary transcription):
//   収穫の繁殖フェイズで、あなたは得た家畜の子1につき、畑ちょうど1に農作物を種まきしてもよい。
//   ("In the breeding phase of each harvest, for each newborn animal you get,
//    you can sow crops in exactly 1 field.")
//
// Identity (ledger row + data/bga-card-specs/D115.json):
//   occupation, no cost, no prerequisites, 0 printed points,
//   `post_play = played_area`, eligible at 2/3/4 players.
//
// Rulings and source distinction:
//   - Official primary sources:
//     (1) Consul Dirigens Deck D printed card text (`card_text` in ledger):
//         triggers in each harvest's breeding phase (not once per game), optional
//         per newborn ("してもよい"), sowing crops ("農作物": grain or vegetable)
//         into at most 1 empty field per newborn gained.
//     (2) Lookout Games 2016 Revised Edition Official Rules p.9 (Harvest -> Breeding):
//         animals breed only if you can accommodate the newborn; an unaccommodated
//         newborn is not obtained.
//   - Unofficial / secondary sources (explicitly distinguished from official):
//     (1) Agricola Revised Edition Unofficial Compendium v4.1 (D115 entry):
//         confirms each harvest breeding phase, 1 empty field per accommodated
//         newborn, and excludes non-crop Wood Field (D075) wood planting.
//     (2) BGA bug #56462 (Confirmed by Tisaac, Fixed by Acerbic 2023-09-26):
//         confirms discarded/unaccommodated newborns must not trigger D115.
//     (3) BGA Japanese Card Wiki (?p=2806) & Play-Agricola (Fodder Planter):
//         confirm normal crop sowing rules (pays 1 grain or vegetable seed from
//         personal supply, places 3 grain / 2 vegetables, legal in final harvest
//         for scoring, and is a card-granted field sow rather than a formal
//         unconditional "Sow" action space — `is_unconditional_sow_action = false`).
//
// Engine wiring (mirrors C071 in this directory):
//   The definition carries `effects: vec![]` and is resolved in the harvest
//   engine (`src/harvest.rs`) at `HarvestSubStage::BreedingPhase`, AFTER
//   `BreedingPlan::apply` runs (so any field plowed by E090 in the same
//   breeding phase is already an empty plowed field). When the owner did not
//   skip breeding (neither C108 nor E058), kept >= 1 newborn (`kept_newborns`),
//   and has at least 1 legal crop sow option (`sow_options`), a
//   `HarvestDecisionWindow` offer with `HarvestFollowUpAction::Sow` opens and
//   enforces `plantings.len() <= kept_newborns(plan)` with distinct empty fields.
//   Accepting sows via canonical `engine::sow` and dispatches `after_sow` with
//   `is_unconditional_sow_action = false` (matching D003/E023/C071).

use crate::breeding::{BirthDestination, BreedingPlan};
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D115 飼い葉の栽培人 (Fodder Planter).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D115".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // Harvest breeding-phase rule resolved by the harvest engine (see header).
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Number of newborn animals actually accommodated (kept) on the farm in this
/// breeding phase. Discarded newborns (`BirthDestination::Discard`) are never
/// "得た家畜の子" and do not grant a sow (Official Rules 2016 p.9; BGA #56462).
pub fn kept_newborns(plan: &BreedingPlan) -> usize {
    plan.births
        .iter()
        .filter(|birth| !matches!(birth.destination, BirthDestination::Discard))
        .count()
}

/// Legal single-field crop plantings for D115 (Grain and Vegetable only).
/// Includes empty plowed farmyard fields, legal B072 pasture-fields, and
/// crop-accepting virtual card fields (e.g. E072 Artichoke Field), while
/// explicitly excluding non-crop wood/stone slots (e.g. D075 Wood Field)
/// because D115 specifies sowing crops ("農作物を種まき").
pub(crate) fn sow_options(player: &crate::model::Player) -> Vec<crate::engine::Plant> {
    use crate::card_field::CardFieldCrop;
    use crate::engine::{card_field_sow_cell, Plant};
    let mut options = crate::on_play_real_actions::furrows_sow_options(player);
    for (index, field) in player.card_fields.iter().enumerate() {
        for (slot, existing) in field.slots.iter().enumerate() {
            if existing.is_some() {
                continue;
            }
            let cell = card_field_sow_cell(index, slot);
            for crop in &field.spec.allowed_crops {
                let Some(base) = (match crop {
                    CardFieldCrop::Grain => Some(Plant {
                        cell,
                        crop: crate::model::Crop::Grain,
                        extra: false,
                    }),
                    CardFieldCrop::Vegetable => Some(Plant {
                        cell,
                        crop: crate::model::Crop::Vegetable,
                        extra: false,
                    }),
                    CardFieldCrop::Wood | CardFieldCrop::Stone => None,
                }) else {
                    continue;
                };
                for extra in [false, true] {
                    if extra && player.extra_sow_crop_per_field == 0 {
                        continue;
                    }
                    let mut planting = base.clone();
                    planting.extra = extra;
                    if crate::engine::sow(&mut player.clone(), std::slice::from_ref(&planting))
                        .is_ok()
                    {
                        options.push(planting);
                    }
                }
            }
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::{card_definition, kept_newborns, sow_options};
    use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardDefinition, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::Plant;
    use crate::harvest::FeedingPlan;
    use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
    use crate::model::{Animal, Config, Crop, Game, Pasture, Player, Tile};
    use crate::pending::{PendingKind, PendingResolution};

    const CARD: &str = "D115";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D115.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D115.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d115_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.is_empty());

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D115 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "飼い葉の栽培人");
        assert_eq!(spec["identity"]["name_en"], "Fodder Planter");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D115 contract");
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
    fn d115_is_collected_exactly_once_into_all_player_counts() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D115 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
            assert!(can_play(&set, card, &Player::new(0, 0), 1, 0), "round 1");
            assert!(can_play(&set, card, &Player::new(0, 0), 14, 0), "round 14");
        }
    }

    // ---------------- kept-newborn counting ----------------

    fn birth(species: Animal, destination: BirthDestination) -> BirthChoice {
        BirthChoice {
            species,
            destination,
        }
    }

    fn plan(births: Vec<BirthChoice>) -> BreedingPlan {
        BreedingPlan {
            births,
            before_birth: None,
            e090_plows: 0,
        }
    }

    #[test]
    fn d115_counts_only_accommodated_newborns() {
        assert_eq!(kept_newborns(&plan(vec![])), 0);
        assert_eq!(
            kept_newborns(&plan(vec![birth(
                Animal::Sheep,
                BirthDestination::Pasture(0)
            )])),
            1
        );
        assert_eq!(
            kept_newborns(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Pasture(0)),
                birth(Animal::Boar, BirthDestination::Stable(7)),
                birth(Animal::Cattle, BirthDestination::Pet),
            ])),
            3
        );
        assert_eq!(
            kept_newborns(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Pasture(0)),
                birth(Animal::Boar, BirthDestination::Discard),
            ])),
            1
        );
        assert_eq!(
            kept_newborns(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Discard),
                birth(Animal::Boar, BirthDestination::Discard),
            ])),
            0
        );
    }

    // ---------------- harvest engine wiring ----------------

    fn game_with_cards(defs: Vec<CardDefinition>) -> Game {
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new((CardSet { definitions: defs }).into());
        game
    }

    fn game_with_d115() -> Game {
        game_with_cards(vec![card_definition()])
    }

    /// Owner with D115 in play, 3 empty plowed fields (cells 0, 1, 2),
    /// 1 grain + 1 vegetable seed, stored food for feeding, and two breeding
    /// pairs (2 sheep in pasture 0, 2 boar in pasture 1) with room for both
    /// newborns.
    fn owner_ready(owner: &mut Player) {
        owner.played_cards.push(CARD.to_owned());
        owner.supply.food = 4;
        owner.supply.grain = 1;
        owner.supply.vegetable = 1;
        for cell in [0usize, 1, 2] {
            owner.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![6, 7],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![8, 9],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        for cell in [6usize, 7] {
            owner.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        for cell in [8usize, 9] {
            owner.farm[cell].tile = Tile::Pasture { id: 1 };
        }
    }

    fn plant(cell: usize, crop: Crop) -> Plant {
        Plant {
            cell,
            crop,
            extra: false,
        }
    }

    fn run_harvest_with_plans(
        game: &mut Game,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
    ) -> bool {
        game.run_harvest_from_stage(HarvestSubStage::FieldPhase, feeding, breeding, None, false)
            .expect("harvest");
        matches!(
            game.pending(),
            Some(p) if matches!(&p.kind, PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == CARD && payload.offer.stage == HarvestSubStage::BreedingPhase)
        )
    }

    fn run_harvest_paused(game: &mut Game) -> bool {
        let feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        run_harvest_with_plans(game, &feeding, &breeding)
    }

    /// Contract case `D115-baby-animals-sow`: 2 accommodated newborns grant up
    /// to 2 field sows; choosing grain on field 0 and vegetable on field 1
    /// pays 1 seed each and places the standard 3-grain / 2-vegetable stacks,
    /// while trying to sow 3 fields (> max_fields) is rejected atomically.
    #[test]
    fn d115_two_accommodated_newborns_sow_up_to_two_fields_and_reject_excess() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].supply.grain = 2;
        assert!(run_harvest_paused(&mut game), "D115 offer must pause");

        let (max_fields, _) = game
            .pending()
            .and_then(|p| p.d115_sow_offer())
            .expect("D115 sow offer");
        assert_eq!(max_fields, 2);

        // Attempting 3 fields with only 2 newborns must fail atomically.
        let before = game.public.clone();
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({
                    "plantings": [
                        plant(0, Crop::Grain),
                        plant(1, Crop::Vegetable),
                        plant(2, Crop::Grain),
                    ]
                }),
            })
            .unwrap_err();
        assert!(
            err.contains("at most 1 field per accommodated newborn"),
            "unexpected error: {err}"
        );
        assert_eq!(game.public, before, "rejected sow must stay atomic");

        // Attempting the same field twice must fail atomically.
        let dup_err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({
                    "plantings": [plant(0, Crop::Grain), plant(0, Crop::Vegetable)]
                }),
            })
            .unwrap_err();
        assert!(
            dup_err.contains("same field twice"),
            "unexpected duplicate error: {dup_err}"
        );
        assert_eq!(game.public, before);

        // Sowing 2 distinct fields succeeds.
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "plantings": [plant(0, Crop::Grain), plant(1, Crop::Vegetable)]
            }),
        })
        .expect("2 sows for 2 newborns must succeed");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(owner.supply.vegetable, 0);
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(owner.animal_count(Animal::Boar), 3);
    }

    /// Optional per newborn: owner with 2 newborns can sow only 1 field or
    /// decline completely without touching fields or seeds.
    #[test]
    fn d115_partial_sow_and_decline_are_both_legal() {
        let mut partial = game_with_d115();
        owner_ready(&mut partial.public.players[0]);
        assert!(run_harvest_paused(&mut partial));
        partial
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "plantings": [plant(1, Crop::Vegetable)] }),
            })
            .expect("partial sow (1 of 2) must succeed");
        assert_eq!(
            partial.public.players[0].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
        assert_eq!(partial.public.players[0].supply.grain, 1);
        assert_eq!(partial.public.players[0].supply.vegetable, 0);

        let mut declined = game_with_d115();
        owner_ready(&mut declined.public.players[0]);
        assert!(run_harvest_paused(&mut declined));
        declined
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Decline,
                chosen_follow_up: None,
                sites: vec![],
            })
            .expect("decline must succeed");
        assert_eq!(declined.public.players[0].supply.grain, 1);
        assert_eq!(declined.public.players[0].supply.vegetable, 1);
        for cell in [0usize, 1, 2] {
            assert_eq!(
                declined.public.players[0].farm[cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            );
        }
    }

    /// Contract case `D115-no-baby-animals`: no breeding pairs -> no newborns ->
    /// D115 offer does not open.
    #[test]
    fn d115_no_baby_animals_does_not_open_offer() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].pastures[0].quantity = 1;
        game.public.players[0].pastures[1].quantity = 1;
        assert!(!run_harvest_paused(&mut game));
        assert!(!game.has_pending());
    }

    /// Contract case `D115-no-empty-fields`: 2 newborns gained, but no empty
    /// field exists -> D115 offer does not open.
    #[test]
    fn d115_no_empty_fields_does_not_open_offer() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        for cell in [0usize, 1, 2] {
            game.public.players[0].farm[cell].tile = Tile::Empty;
        }
        assert!(!run_harvest_paused(&mut game));
        assert!(!game.has_pending());
    }

    /// Contract case `D115-unaccommodated-newborn-excluded`: sheep fits in
    /// pasture 0, boar is discarded (no room) -> only 1 accommodated newborn
    /// gained, so `max_fields == 1` and sowing 2 fields is rejected (Official
    /// Rules 2016 p.9, BGA bug #56462).
    #[test]
    fn d115_unaccommodated_newborn_is_excluded_from_sow_cap() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        // Shrink boar pasture to 1 cell (capacity 2) and occupy pet slot so
        // the boar newborn cannot be accommodated and must be discarded.
        game.public.players[0].pastures[1].cells = vec![8];
        game.public.players[0].farm[9].tile = Tile::Empty;
        game.public.players[0].pet = Some(Animal::Cattle);

        assert!(run_harvest_paused(&mut game));
        let (max_fields, _) = game
            .pending()
            .and_then(|p| p.d115_sow_offer())
            .expect("1 kept newborn still opens D115");
        assert_eq!(max_fields, 1);

        // Trying to sow 2 fields fails because the discarded boar does not count.
        assert!(game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({
                    "plantings": [plant(0, Crop::Grain), plant(1, Crop::Vegetable)]
                }),
            })
            .is_err());

        // Sowing 1 field succeeds.
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "plantings": [plant(0, Crop::Grain)] }),
        })
        .expect("1 field for 1 kept newborn succeeds");
        assert_eq!(
            game.public.players[0].farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
    }

    /// E058 / C108 skip breeding: no newborns are actually gained, so D115
    /// must not open even if the pre-skip breeding plan held births.
    #[test]
    fn d115_does_not_open_when_e058_or_c108_skips_breeding() {
        let mut e058_game = game_with_cards(vec![
            card_definition(),
            crate::cards::per_card_generated::e058::card_definition(),
        ]);
        owner_ready(&mut e058_game.public.players[0]);
        e058_game.public.players[0]
            .played_cards
            .push("E058".to_owned());
        let mut feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
        feeding[0].e058_skip_field_and_breeding = true;
        let breeding: Vec<BreedingPlan> = e058_game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        assert!(!run_harvest_with_plans(&mut e058_game, &feeding, &breeding));
        assert!(!e058_game.has_pending());

        let mut c108_game = game_with_d115();
        owner_ready(&mut c108_game.public.players[0]);
        c108_game.public.players[0].c108_next_harvest_skip.armed = true;
        assert!(!run_harvest_paused(&mut c108_game));
        assert!(!c108_game.has_pending());
    }

    /// Interaction with E090 Dung Collector in the same breeding phase:
    /// E090 plows a new empty field during `BreedingPlan::apply`, and D115's
    /// breeding window immediately offers that newly plowed field for sowing.
    #[test]
    fn d115_can_sow_field_newly_plowed_by_e090_in_same_breeding_phase() {
        let mut game = game_with_cards(vec![
            card_definition(),
            crate::cards::per_card_generated::e090::card_definition(),
        ]);
        let owner = &mut game.public.players[0];
        owner_ready(owner);
        owner.played_cards.push("E090".to_owned());
        owner.supply.food = 5; // 4 for feeding + 1 for E090 plow
                               // Start with NO empty plowed fields: only cell 0 is already sown, so
                               // E090 will plow an adjacent cell (cell 1) and D115 must be able to
                               // sow that freshly plowed field!
        owner.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        owner.farm[1].tile = Tile::Empty;
        owner.farm[2].tile = Tile::Empty;

        let feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
        let mut breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        breeding[0].e090_plows = 1;

        assert!(
            run_harvest_with_plans(&mut game, &feeding, &breeding),
            "D115 must see the field newly plowed by E090"
        );
        let (_, options) = game
            .pending()
            .and_then(|p| p.d115_sow_offer())
            .expect("D115 offer");
        assert!(
            options.contains(&plant(1, Crop::Vegetable)),
            "freshly plowed cell 1 must be offered: {options:?}"
        );
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "plantings": [plant(1, Crop::Vegetable)] }),
        })
        .expect("sowing the E090-plowed field must succeed");
        assert_eq!(
            game.public.players[0].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
    }

    /// Crop-only field rule: D115 excludes wood planting on D075 Wood Field
    /// (Unofficial Compendium ruling: wood is not a crop), while allowing
    /// grain/vegetable on crop-accepting virtual card fields (e.g. E072).
    #[test]
    fn d115_sow_options_allow_crop_card_fields_and_exclude_wood_field() {
        use crate::card_field::{register_card_field, CardFieldSpec};

        let mut p = Player::new(0, 4);
        p.played_cards.push(CARD.to_owned());
        p.supply.grain = 1;
        p.supply.vegetable = 1;
        p.supply.wood = 2;

        register_card_field(&mut p, CardFieldSpec::wood_like_grain("D075", 1, 2)).unwrap();
        register_card_field(&mut p, CardFieldSpec::standard("E072")).unwrap();

        let opts = sow_options(&p);
        assert!(
            !opts.iter().any(|pl| pl.is_wood()),
            "D115 must not offer wood planting on D075: {opts:?}"
        );
        let e072_cell = crate::engine::card_field_sow_cell(1, 0);
        assert!(opts.contains(&plant(e072_cell, Crop::Grain)));
        assert!(opts.contains(&plant(e072_cell, Crop::Vegetable)));
    }

    /// C071 + D115 in the same breeding phase: if C071 consumes the only empty
    /// field, D115 is skipped cleanly rather than opening an empty offer.
    #[test]
    fn d115_skips_cleanly_if_c071_consumes_last_empty_field() {
        let mut game = game_with_cards(vec![
            crate::cards::per_card_generated::c071::card_definition(),
            card_definition(),
        ]);
        let owner = &mut game.public.players[0];
        owner_ready(owner);
        owner.played_cards.push("C071".to_owned());
        owner.farm[1].tile = Tile::Empty;
        owner.farm[2].tile = Tile::Empty;

        let feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.run_harvest_from_stage(
            HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            false,
        )
        .expect("harvest");

        assert!(game.pending().and_then(|p| p.c071_sow_options()).is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "plantings": [plant(0, Crop::Grain)] }),
        })
        .expect("C071 sow must resolve and skip now-empty D115");

        assert!(
            !game.has_pending(),
            "D115 must not stall with zero legal fields after C071"
        );
        assert_eq!(
            game.public.players[0].farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
    }

    /// Round 14 final harvest: D115 still runs in the final breeding phase and
    /// plants crops that count toward final scoring.
    #[test]
    fn d115_works_in_round_14_final_harvest_for_scoring() {
        let mut game = game_with_d115();
        game.public.round = 14;
        owner_ready(&mut game.public.players[0]);
        assert!(run_harvest_paused(&mut game));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "plantings": [plant(0, Crop::Grain), plant(1, Crop::Vegetable)]
            }),
        })
        .expect("R14 D115 sow succeeds");
        assert_eq!(
            game.public.players[0].farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
        assert_eq!(
            game.public.players[0].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
    }
}
