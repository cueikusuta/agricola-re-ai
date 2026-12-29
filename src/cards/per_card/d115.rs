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
//   - Project primary transcription: data/bga-card-base-ledger.csv row D115
//     `card_text` (the repository's permitted card-text transcription field).
//     Issue #3250's spec-confirm records one optional trigger per accommodated
//     newborn and the farm-empty-field scope. The Consul Dirigens PDF is deck
//     rules context only; the checked PDF does not contain D115 printed text and
//     is not cited as that text's primary source.
//   - Official general rules: Lookout Games 2016 Revised Edition Official Rules
//     p.9 (Harvest -> Breeding): animals breed only if you can accommodate the
//     newborn; an unaccommodated newborn is not obtained.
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
//   and has at least 1 legal crop sow option (`sow_options`), one
//   `HarvestDecisionWindow` offer per accommodated newborn opens with
//   `HarvestFollowUpAction::Sow`. Each offer accepts at most one field, so the
//   player makes a separate optional choice for each newborn. The continuation
//   queue presents the next newborn only after the current sow and its
//   `after_sow` effects have resolved. Every sow goes through canonical
//   `engine::sow` and dispatches its own one-field `after_sow` payload with
//   `is_unconditional_sow_action = false` (matching D003/E023/C071). The custom
//   engine path does not promote the spec's unresolved V01/V02/grant_action
//   vocabulary to `bga_checked`.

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

/// Number of newborn animals the owner legally obtains in this breeding phase:
/// every birth the plan keeps (pasture, unfenced stable, pet slot, or card
/// holding space), excluding `BirthDestination::Discard`. The count is based
/// on the breeding event, not final residency; a later E134 transfer does not
/// turn a legally obtained newborn into a discarded one.
pub fn kept_newborns(plan: &BreedingPlan) -> usize {
    plan.births
        .iter()
        .filter(|birth| !matches!(birth.destination, BirthDestination::Discard))
        .count()
}

/// Return the newborn ordinal encoded in a D115 harvest-offer id.
///
/// The id is `D115:<round>:<player-id>:<ordinal>`. Keeping the ordinal in the
/// existing offer id avoids changing the saved harvest-window schema: each
/// ordinal is a separate optional sow decision, rather than a second field in
/// one batched decision.
pub(crate) fn offer_newborn_index(offer_id: &str) -> Option<usize> {
    let mut parts = offer_id.split(':');
    if parts.next()? != "D115" {
        return None;
    }
    parts.next()?.parse::<u8>().ok()?;
    parts.next()?.parse::<usize>().ok()?;
    let index = parts.next()?.parse::<usize>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(index)
}

/// Legal single-field crop plantings for D115 (Grain and Vegetable only).
/// Includes empty plowed farmyard fields and crop-accepting virtual card
/// fields (e.g. E072 Artichoke Field), while explicitly excluding non-crop
/// wood/stone slots (e.g. D075 Wood Field) because D115 specifies sowing
/// crops ("農作物を種まき"). B072 pasture and B072 virtual-field targets are
/// fail-closed excluded: B072's own card grants permission to sow a pasture
/// and only then treats it as a field, whereas D115's Issue #3250 scope is an
/// already existing farm empty field. No official combined D115 x B072 ruling
/// was located, so this boundary remains recorded in the spec rather than
/// being presented as an official ruling.
pub(crate) fn sow_options(player: &crate::model::Player) -> Vec<crate::engine::Plant> {
    use crate::card_field::CardFieldCrop;
    use crate::engine::{card_field_sow_cell, Plant};
    let mut options = crate::on_play_real_actions::furrows_sow_options(player);
    for (index, field) in player.card_fields.iter().enumerate() {
        // B072 grants its own sow permission for a pasture and only treats the
        // pasture as a field after that sow. D115 instead targets an existing
        // farm empty field under Issue #3250. Keep both unregistered pastures
        // and registered B072 virtual-field entries fail-closed pending the
        // recorded combined-ruling question; never turn either into a target.
        if field.spec.card_id.starts_with("B072-pasture-") {
            continue;
        }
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
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert_eq!(spec["review"]["implementation_status"], "in_progress");
        assert!(spec["effects"].is_null());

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

    fn d115_offer_is_open(game: &Game) -> bool {
        game.pending()
            .and_then(|pending| pending.d115_sow_offer())
            .is_some()
    }

    fn resolve_d115_sow(game: &mut Game, plantings: Option<Vec<Plant>>) {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "plantings": plantings }),
        })
        .expect("D115 sow decision must resolve");
    }

    fn decline_remaining_d115_offers(game: &mut Game) {
        while d115_offer_is_open(game) {
            game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Decline,
                chosen_follow_up: None,
                sites: vec![],
            })
            .expect("D115 optional decline must resolve");
        }
    }

    /// Contract case `D115-baby-animals-sow`: 2 accommodated newborns grant
    /// two separate optional sow decisions. Choosing grain on field 0 and
    /// vegetable on field 1 pays 1 seed each and places the standard stacks;
    /// trying to put multiple fields in one newborn's answer is atomic rejection.
    #[test]
    fn d115_two_accommodated_newborns_sow_up_to_two_fields_and_reject_excess() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].supply.grain = 2;
        assert!(run_harvest_paused(&mut game), "D115 offer must pause");

        // The pending offer and its frozen continuation must survive the same
        // save/replay validation used by Web and headless sessions.
        let saved = game.save_json().unwrap();
        let restored = Game::load_json(&saved).unwrap();
        assert_eq!(restored.pending(), game.pending());

        let (max_fields, _) = game
            .pending()
            .and_then(|p| p.d115_sow_offer())
            .expect("first D115 sow offer");
        assert_eq!(max_fields, 1, "each newborn has one decision");

        // A single newborn cannot sow three fields, even though another
        // newborn will receive a later offer. Rejection leaves the pause intact.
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
        assert!(d115_offer_is_open(&game));

        // The legacy site-only shape cannot choose between grain and vegetable
        // (or an extra crop) on the same cell, so it must not silently pick one.
        let ambiguous = game
            .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
                choice: HarvestDecisionChoice::Accept,
                chosen_follow_up: None,
                sites: vec![0],
            })
            .unwrap_err();
        assert!(ambiguous.contains("ambiguous"), "unexpected error: {ambiguous}");
        assert_eq!(game.public, before);
        assert!(d115_offer_is_open(&game));

        // A duplicate-field answer is rejected before either sow can commit.
        let dup_err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({
                    "plantings": [plant(0, Crop::Grain), plant(0, Crop::Vegetable)]
                }),
            })
            .unwrap_err();
        assert!(!dup_err.is_empty());
        assert_eq!(game.public, before);
        assert!(d115_offer_is_open(&game));

        // The first newborn sows one field; the second newborn gets a distinct
        // continuation offer rather than being silently included in the first.
        resolve_d115_sow(&mut game, Some(vec![plant(0, Crop::Grain)]));
        assert!(d115_offer_is_open(&game), "second newborn offer expected");
        let (second_cap, _) = game
            .pending()
            .and_then(|p| p.d115_sow_offer())
            .expect("second D115 sow offer");
        assert_eq!(second_cap, 1);
        resolve_d115_sow(&mut game, Some(vec![plant(1, Crop::Vegetable)]));
        assert!(!d115_offer_is_open(&game));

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

    /// Each newborn's selected field is an independent sow. In particular,
    /// E079 must see two one-field `after_sow` events, not one two-field
    /// payload (which would incorrectly pay only once).
    #[test]
    fn d115_dispatches_after_sow_once_per_selected_field() {
        let mut definitions = vec![card_definition()];
        definitions.extend(
            crate::cards::verified_band_e_cards()
                .into_iter()
                .filter(|card| card.id == "E079"),
        );
        let mut game = game_with_cards(definitions);
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].played_cards.push("E079".to_owned());
        game.public.players[0].supply.grain = 2;
        assert!(run_harvest_paused(&mut game));

        resolve_d115_sow(&mut game, Some(vec![plant(0, Crop::Grain)]));
        assert!(d115_offer_is_open(&game), "second newborn offer expected");
        resolve_d115_sow(&mut game, Some(vec![plant(1, Crop::Grain)]));

        assert_eq!(game.public.players[0].supply.stone, 2);
        assert_eq!(
            game.public.players[0]
                .last_sow_payload
                .as_ref()
                .map(|payload| payload.sown_field_count),
            Some(1),
            "the last payload must describe one field, not the whole selection"
        );
    }

    /// Optional per newborn: owner with 2 newborns can sow only 1 field or
    /// decline completely without touching fields or seeds.
    #[test]
    fn d115_partial_sow_and_decline_are_both_legal() {
        let mut partial = game_with_d115();
        owner_ready(&mut partial.public.players[0]);
        assert!(run_harvest_paused(&mut partial));
        resolve_d115_sow(&mut partial, Some(vec![plant(1, Crop::Vegetable)]));
        decline_remaining_d115_offers(&mut partial);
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
        decline_remaining_d115_offers(&mut declined);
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

    /// After one newborn's sow consumes the last legal field, the next
    /// newborn's queued offer is skipped instead of pausing with no options.
    #[test]
    fn d115_skips_later_newborn_when_no_legal_sow_remains() {
        let mut game = game_with_d115();
        owner_ready(&mut game.public.players[0]);
        for cell in [1usize, 2] {
            game.public.players[0].farm[cell].tile = Tile::Empty;
        }
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.vegetable = 0;
        assert!(run_harvest_paused(&mut game));

        resolve_d115_sow(&mut game, Some(vec![plant(0, Crop::Grain)]));
        assert!(!game.has_pending(), "the empty second offer must be skipped");
        assert_eq!(
            game.public.players[0].farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
    }

    /// A legally obtained newborn still grants D115 when E134 subsequently
    /// stores it on a card. The event count excludes only discarded births,
    /// not a later transfer, and the real harvest path must not duplicate the
    /// animal in its original card holding.
    #[test]
    fn d115_counts_a_legally_obtained_newborn_that_e134_later_stores() {
        let mut game = game_with_cards(vec![
            card_definition(),
            crate::cards::per_card_generated::e134::card_definition(),
        ]);
        owner_ready(&mut game.public.players[0]);
        let owner = &mut game.public.players[0];
        owner.played_cards.push("E134".to_owned());
        owner.pastures.retain(|pasture| pasture.id == 0);
        for cell in [8usize, 9] {
            owner.farm[cell].tile = Tile::Empty;
        }
        owner.card_animal_holdings.push(
            crate::card_animal_hold::CardAnimalHolding::new(
                "E084",
                crate::card_animal_hold::SlotKind::Specific(Animal::Sheep),
                crate::card_animal_hold::SlotCapacity::Fixed(2),
            ),
        );

        let mut feeding = vec![FeedingPlan::default(), FeedingPlan::default()];
        feeding[0].e134_store_newborn = Some(Animal::Sheep);
        let mut breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        breeding[0].births[0].destination =
            BirthDestination::Card("E084".to_owned());
        assert_eq!(kept_newborns(&breeding[0]), 1);

        // Run the real harvest pipeline: E134 then moves exactly that newborn
        // to its card storage; it is not duplicated in the original holding.
        game.run_harvest_from_stage(
            HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            false,
        )
        .expect("D115 offer and E134 transfer");
        assert!(d115_offer_is_open(&game), "one obtained birth grants one offer");
        decline_remaining_d115_offers(&mut game);

        let owner = &game.public.players[0];
        assert_eq!(owner.pastures[0].quantity, 2);
        assert!(owner.card_animal_holdings[0].animals.is_empty());
        assert_eq!(
            game.public.card_storage(0, "E134")
                .map(|storage| storage.stack.as_slice()),
            Some(&[crate::card_storage::CardStorageItem::Animal(Animal::Sheep)][..])
        );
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
        decline_remaining_d115_offers(&mut game);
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

    /// B072's own permission to sow a pasture does not make that pasture an
    /// already-existing farm field for D115. Keep the fail-closed target scope
    /// for both an unregistered eligible pasture and its registered virtual
    /// field representation pending the recorded combined-ruling question.
    #[test]
    fn d115_sow_options_exclude_b072_pasture() {
        use crate::card_field::{register_card_field, CardFieldSpec};

        let mut p = Player::new(0, 4);
        p.played_cards.push("B072".to_owned());
        p.supply.grain = 1;
        p.supply.vegetable = 1;
        p.pastures.push(Pasture {
            id: 7,
            cells: vec![10, 11],
            animal: None,
            quantity: 0,
        });
        for cell in [10usize, 11] {
            p.farm[cell].tile = Tile::Pasture { id: 7 };
        }

        let opts = sow_options(&p);
        assert!(!opts.iter().any(|planting| planting.cell == 10 || planting.cell == 11));

        register_card_field(&mut p, CardFieldSpec::standard("B072-pasture-7")).unwrap();
        let registered_cell = crate::engine::card_field_sow_cell(0, 0);
        let opts = sow_options(&p);
        assert!(!opts.iter().any(|planting| planting.cell == registered_cell));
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
        resolve_d115_sow(&mut game, Some(vec![plant(0, Crop::Grain)]));
        assert!(d115_offer_is_open(&game), "second final-harvest newborn offer expected");
        resolve_d115_sow(&mut game, Some(vec![plant(1, Crop::Vegetable)]));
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
