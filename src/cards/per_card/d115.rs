// D115 飼い葉の栽培人 (Fodder Planter) - per-card definition (Issue #3254).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D115 飼い葉の栽培人 (Fodder Planter).
///
/// Occupation, no cost, 0 printed points, no prerequisites (ledger row D115;
/// printed body: 「収穫の繁殖フェイズで、あなたは得た家畜の子1につき、畑ちょうど1に
/// 農作物を種まきしてもよい。」).
///
/// The effect is plan-driven like the sibling E090 肥料収集家 per-newborn
/// plow: the owner's `BreedingPlan` carries `d115_sows`, validated and
/// applied in `crate::breeding::BreedingPlan::apply` (the same function the
/// harvest's breeding phase calls at `src/harvest.rs`):
///
/// - up to one sow per accommodated newborn actually gained; discarded
///   newborns grant nothing (Official Rules 2016 p.9, BGA bug #56462
///   "Fodder Planter must NOT trigger for unaccommodated/discarded
///   newborns", recorded in data/bga-card-specs/D115.json);
/// - each sow targets exactly 1 empty plowed field of the home farm
///   (「畑ちょうど1」) and uses normal sow rules through the canonical
///   `engine::sow`: 1 grain or vegetable seed paid from the personal supply,
///   standard 3-grain / 2-vegetable stack. The empty-field check runs after
///   births and E090 plows, so a field E090 plowed in the same breeding
///   phase is a legal target (B072 pasture cells and E072 card-field slots
///   stay excluded);
/// - the sow is optional per newborn, so an empty `d115_sows` declines.
///
/// The definition itself carries no `CardEffect`: the played card is detected
/// in `apply` via `played_cards`, exactly like `e090_plows`.
///
/// Spec: data/bga-card-specs/D115.json; contract: data/bga-card-tests/D115.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D115".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
    use crate::cards::{card_set_for_game, CardKind, PostPlayDestination};
    use crate::engine::Plant;
    use crate::model::{Animal, Config, Crop, Game, Pasture, Player, Tile};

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
        assert_eq!(definition.id, "D115");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, Vec::<(crate::model::Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the breeding-phase sow is plan-driven, not a CardEffect"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D115 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "飼い葉の栽培人");
        assert_eq!(spec["identity"]["name_en"], "Fodder Planter");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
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
    fn d115_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D115 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, Vec::<(crate::model::Good, u32)>::new());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- effect: one optional sow per gained newborn ----------------

    /// A player with D115 in play, a sheep pair (pet + stable) with one free
    /// stable for the newborn, a boar pair on a roomy pasture, and three
    /// plowed empty fields plus one seed of each crop.
    fn d115_player() -> Player {
        let mut p = Player::new(0, 4);
        p.played_cards.push(CARD.to_owned());
        p.pet = Some(Animal::Sheep);
        p.farm[13].stable = true;
        p.farm[13].stable_animal = Some(Animal::Sheep);
        p.farm[14].stable = true;
        p.farm[12].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![12, 11],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        for cell in [0usize, 1, 2] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        p.supply.grain = 1;
        p.supply.vegetable = 1;
        p
    }

    /// Sheep + boar births with both newborns accommodated (stable + pasture).
    fn two_gained_births() -> Vec<BirthChoice> {
        vec![
            BirthChoice {
                species: Animal::Sheep,
                destination: BirthDestination::Stable(14),
            },
            BirthChoice {
                species: Animal::Boar,
                destination: BirthDestination::Pasture(0),
            },
        ]
    }

    fn sow(cell: usize, crop: Crop) -> Plant {
        Plant {
            cell,
            crop,
            extra: false,
        }
    }

    /// Contract case `D115-baby-animals-sow`: 2 accommodated newborns grant up
    /// to 2 sows; each pays its 1 seed and fills exactly 1 empty plowed field
    /// with the standard 3-grain / 2-vegetable stack.
    #[test]
    fn d115_sows_one_empty_field_per_accommodated_newborn() {
        let mut p = d115_player();
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain), sow(1, Crop::Vegetable)],
        };
        plan.apply(&mut p).expect("both sows are legal");
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(p.supply.grain, 0, "1 grain seed paid");
        assert_eq!(p.supply.vegetable, 0, "1 vegetable seed paid");
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Boar), 3);
        assert_eq!(
            p.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "untouched field"
        );
    }

    /// The sow is optional per newborn: an empty `d115_sows` declines and
    /// leaves the fields and seeds untouched (plan-driven default of
    /// `BreedingPlan::simple`), while the births still apply.
    #[test]
    fn d115_declining_sows_changes_nothing() {
        let mut p = d115_player();
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![],
        };
        plan.apply(&mut p).expect("decline is always legal");
        assert_eq!(p.animal_count(Animal::Sheep), 3, "births still apply");
        for cell in [0usize, 1, 2] {
            assert_eq!(
                p.farm[cell].tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            );
        }
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);
    }

    /// Contract case `D115-no-baby-animals`: no newborn gained -> no sow.
    /// A breeder-less player makes `births: []` a valid plan.
    #[test]
    fn d115_without_newborns_grants_no_sow() {
        let mut p = Player::new(0, 4);
        p.played_cards.push(CARD.to_owned());
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.supply.grain = 1;
        let plan = BreedingPlan {
            births: vec![],
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        let err = plan.apply(&mut p).unwrap_err();
        assert!(err.contains("d115_sows exceeds"), "unexpected error: {err}");
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the rejected sow changed nothing"
        );
        assert_eq!(p.supply.grain, 1);
    }

    /// Contract case `D115-unaccommodated-newborn-excluded`: a discarded
    /// newborn is not "得た" and grants no sow (Official Rules 2016 p.9,
    /// BGA bug #56462).
    #[test]
    fn d115_discarded_newborn_does_not_grant_a_sow() {
        let mut p = d115_player();
        let births = vec![
            BirthChoice {
                species: Animal::Sheep,
                destination: BirthDestination::Stable(14),
            },
            BirthChoice {
                species: Animal::Boar,
                destination: BirthDestination::Discard,
            },
        ];
        let too_many = BreedingPlan {
            births: births.clone(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain), sow(1, Crop::Vegetable)],
        };
        assert!(too_many.apply(&mut p).is_err());
        let single = BreedingPlan {
            births,
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        single.apply(&mut p).expect("1 gained newborn grants 1 sow");
        assert_eq!(p.animal_count(Animal::Boar), 2, "discarded boar is gone");
    }

    /// The sow grant belongs to the played D115 card.
    #[test]
    fn d115_sow_requires_the_card_in_play() {
        let mut p = d115_player();
        p.played_cards.clear();
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        let err = plan.apply(&mut p).unwrap_err();
        assert!(err.contains("requires D115"), "unexpected error: {err}");
    }

    /// Contract case `D115-no-empty-fields`: 「畑ちょうど1」 needs an empty
    /// plowed field — unplowed cells, sown fields and duplicate cells fail,
    /// and a failed plan leaves the player untouched (atomic apply).
    #[test]
    fn d115_sow_needs_exactly_one_empty_plowed_field() {
        let mut p = d115_player();
        let before = p.clone();
        let births = two_gained_births();

        // Cell 5 was never plowed.
        let unplowed = BreedingPlan {
            births: births.clone(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(5, Crop::Grain)],
        };
        assert!(unplowed.apply(&mut p).is_err());

        // Cell 0 already holds a crop stack.
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let sown = BreedingPlan {
            births: births.clone(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        assert!(sown.apply(&mut p).is_err());

        // The same field twice is not "畑ちょうど1" per sow.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let duplicated = BreedingPlan {
            births: births.clone(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain), sow(0, Crop::Grain)],
        };
        assert!(duplicated.apply(&mut p).is_err());

        // Out-of-farm cells never address a home field.
        let card_cell = BreedingPlan {
            births,
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(usize::MAX, Crop::Grain)],
        };
        assert!(card_cell.apply(&mut p).is_err());

        assert_eq!(p, before, "failed plans are atomic");
    }

    /// Normal sow rules: a sow without the seed in the personal supply fails
    /// and changes nothing.
    #[test]
    fn d115_sow_pays_its_seed_from_the_supply() {
        let mut p = d115_player();
        p.supply.grain = 0;
        let before = p.clone();
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        assert!(plan.apply(&mut p).is_err());
        assert_eq!(p, before);
    }

    /// The empty-plowed-field check reads the board AFTER the E090 plows:
    /// a cell unplowed at the start of the breeding phase but plowed by E090
    /// in the same phase is a legal D115 target. The plow still pays its
    /// 1 food and the sow its 1 seed with the standard 3-grain stack, while
    /// a cell E090 did NOT plow stays rejected (atomic plan).
    #[test]
    fn d115_sow_may_target_the_field_e090_plows_in_the_same_phase() {
        let mut p = d115_player();
        p.played_cards.push("E090".to_owned());
        // Fields already sit on cells 0-2, so E090's deterministic first-fit
        // plow lands on the unplowed cell 3 (adjacent to field cell 2).
        assert!(matches!(p.farm[3].tile, Tile::Empty));
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 1,
            d115_sows: vec![sow(3, Crop::Grain)],
        };
        plan.apply(&mut p)
            .expect("E090 plows cell 3 before the sow");
        assert_eq!(p.supply.food, 3, "1 food paid for the E090 plow");
        assert_eq!(p.supply.grain, 0, "1 grain seed paid for the D115 sow");
        assert_eq!(
            p.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            },
            "the E090-plowed field takes the standard 3-grain stack"
        );
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Boar), 3);

        // The check is still enforced after the plows: with a single E090
        // plow landing on cell 3, cell 4 stays unplowed, so sowing it fails
        // and leaves the player untouched.
        let mut q = d115_player();
        q.played_cards.push("E090".to_owned());
        let before = q.clone();
        let rejected = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 1,
            d115_sows: vec![sow(4, Crop::Grain)],
        };
        let err = rejected.apply(&mut q).unwrap_err();
        assert!(
            err.contains("d115_sow needs exactly 1 empty plowed field"),
            "unexpected error: {err}"
        );
        assert_eq!(q, before, "failed plans are atomic");
    }

    // ---------------- serialization / game plumbing ----------------

    #[test]
    fn d115_plan_json_round_trips_and_old_plans_default_to_no_sows() {
        let plan = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain)],
        };
        let restored: BreedingPlan =
            serde_json::from_value(serde_json::to_value(&plan).unwrap()).unwrap();
        assert_eq!(restored.d115_sows, plan.d115_sows);

        // A legacy plan JSON without `d115_sows` (pre-D115 saves/replays)
        // deserializes with no sows, keeping LOG_VERSION=5 bytes identical.
        let legacy = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![],
        };
        let mut value = serde_json::to_value(&legacy).unwrap();
        assert!(
            value.as_object_mut().unwrap().remove("d115_sows").is_none(),
            "empty sows are omitted from serialization"
        );
        let restored: BreedingPlan = serde_json::from_value(value).unwrap();
        assert!(restored.d115_sows.is_empty());
    }

    /// The full harvest applies the plan's sows during the breeding phase
    /// (`src/harvest.rs` calls `BreedingPlan::apply` per player).
    #[test]
    fn d115_harvest_breeding_phase_applies_the_sows() {
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(
            crate::cards::CardSet {
                definitions: vec![card_definition()],
            }
            .into_indexed(),
        );
        game.public.round = 4;
        game.public.players[0] = d115_player();
        game.public.players[1].supply.food = 4;
        let mut breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        breeding[0] = BreedingPlan {
            births: two_gained_births(),
            before_birth: None,
            e090_plows: 0,
            d115_sows: vec![sow(0, Crop::Grain), sow(1, Crop::Vegetable)],
        };
        let feeding = vec![crate::harvest::FeedingPlan::default(); 2];
        game.harvest(&feeding, &breeding)
            .expect("harvest with D115 sows succeeds");
        let p = &game.public.players[0];
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);
    }

    #[test]
    fn d115_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
