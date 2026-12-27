// E062 発酵生地 (Sour Dough) - per-card definition (Issue #3600).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Identity (data/bga-card-base-ledger.csv row E062 and data/bga-card-specs/
// E062.json, which agree): minor improvement, no play cost (`cost = none`,
// `cost_alternative = none`), prerequisite 「職業3とパン焼き進歩1」, 1 printed
// victory point, role tag パン焼き, `post_play = played_area`, `ban = none`,
// `base_2016 = no` (E deck), listed and playable on BGA. The E-deck
// player-count eligibility columns are `unknown` in the ledger, so no
// `MinimumPlayers` prerequisite is declared here (unlike the D-deck Consul
// Dirigens gate, e.g. D134 牡蠣食べ).
//
// Printed effect, in my own words below (the verbatim transcription stays in the
// ledger `card_text` column, and only a pinned copy of that column is repeated in
// the tests, following src/cards/per_card/d124.rs; AGENTS.md #6): once per round,
// if every player still has at least one unplaced person, the owner may skip
// placing a person on their work-phase turn - keeping that person unplaced for
// a later turn in the same round - and take a "Bake Bread" action instead.
//
// IMPLEMENTED HALF: the play gate only. Both printed prerequisites ride
// existing `CardRequirement` vocabulary; no variant or field is invented (docs/
// agents/card-worker.md §3):
// - 「職業3」 -> `CardEffect::Prerequisite { MinimumOccupations(3) }`, counted by
//   `play_cost::occupation_count` over the ids in `Player::played_cards`.
// - 「パン焼き進歩1」 -> `CardEffect::Prerequisite { HasImprovementAnyOf }` over
//   the improvements that actually enable a Bake Bread action, listed once in
//   `baking_improvements()` below.
// `prerequisites_met_in_context` ANDs every `Prerequisite` effect, and the
// engine play arms funnel through `play_validate_pay_with_plan`, which rejects
// an unmet prerequisite BEFORE anything is paid or moved - so the gate holds on
// the real turn path, not only in the boardless validator (asserted by
// `e062_engine_play_is_gated_and_lands_in_the_played_area`).
//
// NOT IMPLEMENTED: the once-per-round effect. Skipping a person placement
// without consuming the person and taking a different action in its place is the
// V05 `replace_action` turn-flow change, whose trigger (V01
// `before_worker_placement`) and predicate (V02
// `has_unplaced_person(scope = all_players, min = 1)`) are still unformalized in
// the core vocabulary. V02 also names the prerequisite predicate
// `improvement_matches(kind = "baking")`, and that half needs no new variant:
// `HasImprovementAnyOf` over `baking_improvements()` reads the same category off
// the improvement list the engine already keeps, so the play gate below does not
// depend on the unwired trigger.
// The building blocks exist but the live work phase never
// consults them: `turn_flow_ops::ActionReplacementRule`,
// `turn_flow_ops::ReplaceableAction::BakeBread`,
// `turn_flow_ops::apply_skip_next_placement` and
// `worker_placement_ops::TurnOrderException::DeferredSkip` are dead code as far
// as `Game` is concerned - the same gap D134 牡蠣食べ records for its skip duty,
// and E063 鉄窯 / E064 簡易窯 record for their baking-capability registration
// (the V04 `counts_as_baking_improvement` gap). Wiring E062 needs work-phase
// turn-order machinery that lives outside this Issue's scope ("src/cards/ 配下の
// E062 定義・配線とそのテストのみ"), so the effect stays recorded in
// `data/bga-card-specs/E062.json` `review.unresolved_fields` instead of being
// approximated with an unrelated `CardEffect` (no dummy effects, card-worker
// §4). Nothing here grants a bake: the card currently buys its printed point and
// its prerequisites only.
//
// The spec JSON and the ledger row are deliberately untouched.
// `scripts/validate_bga_card_specs.py` requires the two status records to agree
// (both stay `not_started` while the effect is unwired), and
// `scripts/build_bga_card_specs.py` regenerates the committed spec snapshots in
// the `bga-spec-contract` workflow, so hand-editing one JSON file would break
// that reproducibility check. The status flip belongs to the ledger batch step
// (E068 / D134 / E119 precedent). The decided semantics of the unwired half
// already live in `src/hard_cluster_6_ops.rs` (`e062_play_prerequisites_met`,
// `e062_all_players_have_unplaced_person`) and are asserted below, so this
// definition and those helpers cannot drift apart.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so E062
// reaches the default registry, the builtin catalog and the deal pools exactly
// once with no band-file literal (a second literal would be a duplicate
// definition site, which `scripts/audit_card_reachability.py --check` rejects).
//
// Sources checked (2026-12-25; AGENTS.md #3). My own words; no rulebook PDF,
// card image or card text is added to the repository or the PR.
// - Primary in-repo authority: ledger row E062 (cost `none`, prerequisite
//   「職業3とパン焼き進歩1」, 1 printed point, `card_text`) and
//   `data/bga-card-specs/E062.json` (`review.status = needs_resolution`,
//   V01/V02/V05 recorded in `review.unresolved_fields`), with the executable
//   contract `data/bga-card-tests/E062.json` (`E062-use`, `E062-not-all`,
//   `E062-once-per-round`, `E062-prereq`).
// - Official: the 2016 revised Lookout rules define the Bake Bread action and
//   the person-placement turn this card modifies, but no official Lookout
//   erratum names E062, so nothing beyond the printed text is claimed here.
// - Unofficial (cross-check only, never sole authority): the Agricola Revised
//   Edition Unofficial Compendium v4.1
//   (https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1,
//   checked 2026-12-25) prints "Sour Dough (1VP. Req 3 Occs and 1 Baking
//   Improvement.) Once per round, if all players have at least 1 person left to
//   place, you can skip placing a person and take a 'Bake Bread' action
//   instead.", which matches the ledger; and the third-party BGA card wiki page
//   for E062 (https://agricola.cloudfree.jp/?p=2691, page updated 2024-10-10,
//   checked 2026-12-25) lists 小進歩 / 条件 職業3とパン焼き進歩1 / コスト なし /
//   役割 パン焼き / 勝利点 1 with the same effect text and no comments or
//   developer ruling. Both agree with the ledger. The printed "1 Baking
//   Improvement" is read as "an improvement you can bake with", which is exactly
//   the set the engine's own bake gate accepts (`engine::can_bake_bread`) -
//   asserted below rather than assumed.
// - In-repo decision record: docs/rule-decisions.md 2026-12-14 Lane-C Batch
//   C2-7 section 5 already settles what the effect means - own work-phase turn,
//   evaluated right before placing a person, every player still holding at least
//   one unplaced person, the skipped person NOT consumed and kept for a later
//   turn of the same round, and the turn then passing to the next player - while
//   keeping the card on `needs_resolution` for exactly the V01/V02/V05 blockers.
//   The BGA wiki's own 寸評 gloss 「手番なし」 (no turn consumed) contradicts that
//   record; it is a third-party comment rather than a ruling, so it is not
//   followed here.
// - Still open, and therefore NOT decided here: whether activating E062 with no
//   grain in stock is legal at all. BGA bug #76854 (recorded in the same
//   document, E057 section) states that a Bake Bread action implies converting at
//   least one grain, but no source says whether the replacement is then simply
//   unavailable or is offered and fails. It belongs to the unwired effect half.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Improvement;

/// The printed 「パン焼き進歩」 (baking improvement) category: every base
/// improvement that lets its owner take a Bake Bread action, i.e. the two
/// fireplaces, the two cooking hearths and the two ovens. The tests assert this
/// list is exactly what `engine::can_bake_bread` accepts, so the prerequisite
/// never blocks a player who could bake anyway.
///
/// The narrower existing variant `CardRequirement::HasCookingImprovement` is
/// deliberately NOT reused: it reads `Improvement::is_cooking()`, which names only
/// the fireplaces and the hearths and not the ovens, so it would block a player who
/// can bake perfectly well. `HasImprovementAnyOf` over this list is the bake
/// category the printed prerequisite means.
///
/// Minor improvements that would also count as baking improvements (E063 鉄窯,
/// E064 簡易窯) are registered nowhere in the engine yet - the V04 gap their own
/// spec JSONs record - so they are intentionally absent; widening this list is a
/// vocabulary task, not a change to E062's printed rule.
pub fn baking_improvements() -> Vec<Improvement> {
    vec![
        Improvement::Fireplace2,
        Improvement::Fireplace3,
        Improvement::Hearth4,
        Improvement::Hearth5,
        Improvement::ClayOven,
        Improvement::StoneOven,
    ]
}

/// Returns the CardDefinition for E062 発酵生地 (Sour Dough).
///
/// Minor improvement, no cost, 1 printed point, and the two printed play
/// prerequisites. The once-per-round "skip a placement, bake instead" effect has
/// no engine vocabulary yet - see the file header.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E062".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: baking_improvements(),
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{baking_improvements, card_definition};
    use crate::card_pool::builtin_implemented_cards;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_basic_card_set,
        CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, Player, Space};
    use crate::registry::build_default_registry;
    use serde_json::Value;

    const CARD: &str = "E062";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E062.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E062.json"
    ));
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    /// The ledger `card_text` verbatim: the authority for the unwired half.
    const LEDGER_TEXT: &str = "各ラウンドに1回、すべてのプレイヤーが配置していない人物を1人以上残しているなら、人物の配置をスキップすることで「パンを焼く」アクションを得ることができる。";
    /// Stand-in occupations. `occupation_count` resolves the ids already in
    /// `Player::played_cards` through the set, so the gate needs them defined.
    const OCCUPATIONS: [&str; 3] = ["E062-T1", "E062-T2", "E062-T3"];

    fn spec() -> Value {
        serde_json::from_str(SPEC).expect("E062 spec JSON")
    }

    fn contract() -> Value {
        serde_json::from_str(TESTS).expect("E062 contract JSON")
    }

    /// A JSON array of strings as owned strings, for readable comparisons.
    fn string_array(value: &Value) -> Vec<String> {
        value
            .as_array()
            .expect("expected a JSON array of strings")
            .iter()
            .map(|entry| entry.as_str().expect("expected a JSON string").to_owned())
            .collect()
    }

    fn ledger_row() -> Vec<&'static str> {
        LEDGER
            .lines()
            .find(|line| line.starts_with("E062,"))
            .expect("the base ledger must carry an E062 row")
            .split(',')
            .collect()
    }

    fn occupation(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// E062 plus its three stand-in occupations, for the boardless validator.
    fn set() -> CardSet {
        CardSet {
            definitions: vec![
                card_definition(),
                occupation(OCCUPATIONS[0]),
                occupation(OCCUPATIONS[1]),
                occupation(OCCUPATIONS[2]),
            ],
        }
    }

    /// A player with the first `count` stand-in occupations in play and 2 food.
    fn owner_with_occupations(count: usize) -> Player {
        let mut player = Player::new(0, 2);
        for id in OCCUPATIONS.into_iter().take(count) {
            player.played_cards.push(id.to_owned());
        }
        player
    }

    /// The live work-phase action that plays a minor improvement from hand.
    fn play_minor(id: &str) -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: id.to_owned(),
            },
        }
    }

    // ---------------- definition / ledger / spec / contract ----------------

    #[test]
    fn e062_definition_matches_the_ledger_spec_and_prerequisites() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "E062 is printed without a cost");
        assert_eq!(definition.points, 1, "E062 prints 1 victory point");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.use_limit, None);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovementAnyOf {
                        improvements: baking_improvements(),
                    },
                },
            ],
            "the definition carries exactly the two printed prerequisites"
        );

        let spec = spec();
        let play = &spec["play"];
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "発酵生地");
        assert_eq!(spec["identity"]["name_en"], "Sour Dough");
        assert_eq!(play["action"], "minor_improvement");
        assert!(
            play["cost"].as_array().expect("cost array").is_empty(),
            "the spec prints no play cost for E062"
        );
        assert_eq!(play["printed_points"], 1);
        assert_eq!(play["prerequisites"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(play["prerequisites"][0]["predicate"], "occupation_count");
        assert_eq!(play["prerequisites"][0]["params"]["n"], 3);
        assert_eq!(play["prerequisites"][1]["predicate"], "improvement_matches");
        assert_eq!(play["prerequisites"][1]["params"]["kind"], "baking");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["bga"]["base_2016"], "no",
            "E062 is an E-deck card, so no base-2016 gate applies to it"
        );

        // The effect half: recorded in the spec, not expressible in code yet.
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "before_worker_placement");
        assert_eq!(effect["frequency"], "once_per_round");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["snapshot"], "before_event");
        assert_eq!(effect["decision_owner"], "owner");
        let condition = &effect["conditions"][0];
        assert_eq!(condition["predicate"], "has_unplaced_person");
        assert_eq!(condition["params"]["scope"], "all_players");
        assert_eq!(condition["params"]["min"], 1);
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "other");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["kind"], "replace_action");
        assert_eq!(step["params"]["from_action"], "place_person_turn");
        assert_eq!(step["params"]["to_action"], "bake_bread");
        assert_eq!(step["params"]["consumes_person"], false);

        let review = &spec["review"];
        let contract = contract();
        let cases = contract["cases"].as_array().expect("contract cases array");
        let case_ids: Vec<String> = cases
            .iter()
            .map(|case| {
                case["id"]
                    .as_str()
                    .expect("each contract case needs an id")
                    .to_owned()
            })
            .collect();
        assert_eq!(
            case_ids,
            vec![
                "E062-use".to_owned(),
                "E062-not-all".to_owned(),
                "E062-once-per-round".to_owned(),
                "E062-prereq".to_owned(),
            ],
            "the contract must carry exactly its four cases, in order"
        );
        let advertised = string_array(&review["test_case_ids"]);
        assert_eq!(
            advertised, case_ids,
            "the spec must advertise exactly the contract cases"
        );
        // Contract E062-prereq is the one case the implemented half can serve.
        let prereq = &cases[3];
        assert_eq!(prereq["scope"], "legal_play");
        assert_eq!(prereq["setup"]["occupations_in_play"], 3);
        assert_eq!(prereq["setup"]["baking_improvements_in_play"], 0);
        assert_eq!(
            prereq["expected"]["legal"], false,
            "E062-prereq: three occupations without a baking improvement is unplayable"
        );
        for case in cases.iter().take(3) {
            assert_eq!(
                case["scope"], "effect_only",
                "the three effect cases stay outside the implemented half"
            );
        }

        let row = ledger_row();
        assert_eq!(row[1], "E");
        assert_eq!(row[2], "minor_improvement");
        assert_eq!(row[3], "発酵生地");
        assert_eq!(row[4], "Sour Dough");
        assert_eq!(row[5], "minor_improvement");
        assert_eq!(row[6], "none", "the ledger cost column carries no cost");
        assert_eq!(row[7], "none", "the ledger has no alternative cost");
        assert_eq!(row[8], "職業3とパン焼き進歩1");
        assert_eq!(row[9], "1", "the ledger prints one victory point");
        assert_eq!(row[12], "パン焼き", "the ledger role is baking");
        assert_eq!(row[15], "no", "E062 is not part of the base 2016 deck");
        assert_eq!(row[32], LEDGER_TEXT, "the ledger card_text is authoritative");
    }

    // ---------------- play gate (contract E062-prereq) ----------------

    #[test]
    fn e062_prerequisite_rejects_three_occupations_without_a_baking_improvement() {
        let set = set();
        let card = set.definition(CARD).expect("E062 must be in the set");

        // Contract case E062-prereq: three occupations, no baking improvement.
        let occupations_only = owner_with_occupations(3);
        assert!(
            !can_play(&set, card, &occupations_only, 6, 0),
            "the printed prerequisite needs both of its halves"
        );

        // Improvements that cannot bake do not satisfy パン焼き進歩.
        let mut non_baking = owner_with_occupations(3);
        non_baking.improvements.push(Improvement::Well);
        non_baking.improvements.push(Improvement::Pottery);
        assert!(
            !can_play(&set, card, &non_baking, 6, 0),
            "a well or a pottery is no baking improvement at all"
        );

        // A baking improvement without the three occupations still fails.
        let mut two_occupations = owner_with_occupations(2);
        two_occupations.improvements.push(Improvement::Fireplace2);
        assert!(
            !can_play(&set, card, &two_occupations, 6, 0),
            "the printed occupation minimum is three, not a formality"
        );

        // Both halves satisfied: playable, and free.
        let mut ready = owner_with_occupations(3);
        ready.improvements.push(Improvement::Fireplace2);
        assert!(
            can_play(&set, card, &ready, 6, 0),
            "three occupations plus a baking improvement satisfy the printed gate"
        );
        assert_eq!(ready.supply.food, 2, "E062 requires no payment at all");
    }

    #[test]
    fn e062_baking_prerequisite_accepts_every_improvement_that_can_bake() {
        let set = set();
        let card = set.definition(CARD).expect("E062 must be in the set");

        // The declared category: four cooking improvements plus the two ovens.
        assert_eq!(
            baking_improvements(),
            vec![
                Improvement::Fireplace2,
                Improvement::Fireplace3,
                Improvement::Hearth4,
                Improvement::Hearth5,
                Improvement::ClayOven,
                Improvement::StoneOven,
            ]
        );

        // Each branch of the OR is sufficient on its own, and the accepted set
        // is exactly what the engine's own bake gate takes, so 「パン焼き進歩」
        // reads as "you can bake" rather than as a hand-picked list.
        for improvement in Improvement::ALL {
            let mut player = owner_with_occupations(3);
            player.supply.grain = 1;
            player.improvements.push(improvement);
            let can_bake = crate::engine::can_bake_bread(&player);
            assert_eq!(
                can_play(&set, card, &player, 6, 0),
                can_bake,
                "E062 must accept this improvement precisely when it enables a bake"
            );
        }
    }

    #[test]
    fn e062_reads_the_bake_category_rather_than_the_cooking_one() {
        let set = set();
        let card = set.definition(CARD).expect("E062 must be in the set");
        // The narrow existing category `CardRequirement::HasCookingImprovement`
        // reads `Improvement::is_cooking()`: the two fireplaces and the two
        // hearths, and NOT the ovens. 「パン焼き進歩」 is the category whose owner
        // can take a Bake Bread action, so an oven alone must satisfy this gate -
        // which is why the definition spells the six out through
        // `HasImprovementAnyOf` instead of borrowing the cooking variant.
        for oven in [Improvement::ClayOven, Improvement::StoneOven] {
            let mut player = owner_with_occupations(3);
            player.supply.grain = 1;
            player.improvements.push(oven);
            assert!(
                !crate::vocab_ext_ops::has_cooking_improvement(&player),
                "the cooking category must exclude {oven:?}, or the two gates would be redundant"
            );
            assert!(
                can_play(&set, card, &player, 6, 0),
                "an oven owner can bake, so 「パン焼き進歩1」 is satisfied"
            );
        }
    }

    // ---------------- live engine play path ----------------

    /// A two-player game with E062 in seat 0's hand, built through the real deal
    /// so the card zones stay valid for `Game::validate`. The three stand-in
    /// occupations join the pool too: they are effect-free and print no points, so
    /// satisfying 「職業3」 can never make an unrelated card fire.
    fn live_game() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        // The per-card collector may already hold E062; a second definition would
        // break the card-zone partition.
        if set.definition(CARD).is_none() {
            set.definitions.push(card_definition());
        }
        // The stand-in occupations must be dealt like any other card: an id that
        // never entered the pool would leave the played area outside the
        // hands/played/discards/undealt partition `Game::validate` enforces.
        for id in OCCUPATIONS {
            if set.definition(id).is_none() {
                set.definitions.push(occupation(id));
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 62,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        let id = CARD.to_owned();
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|card| card != &id);
        }
        game.cards.undealt.retain(|card| card != &id);
        game.cards.hands[0].push(id);
        game.public.active_player = 0;
        game
    }

    /// Move the three stand-in occupations from their dealt zone into seat 0's
    /// played area, which keeps every card in exactly one zone.
    fn put_three_occupations_in_play(game: &mut Game) {
        for id in OCCUPATIONS {
            for hand in game.cards.hands.iter_mut() {
                hand.retain(|card| card != id);
            }
            game.cards.undealt.retain(|card| card != id);
            game.public.players[0].played_cards.push(id.to_owned());
        }
    }

    /// Give seat 0 a baking improvement the legal way. A major improvement lives
    /// in exactly one place - the market starts with all ten, and `Game::validate`
    /// rejects a piece that sits in the market while also standing on a player's
    /// table - so the oven is moved off the market instead of merely pushed onto
    /// the player.
    fn grant_baking_improvement(game: &mut Game, improvement: Improvement) {
        let market = &mut game.public.improvement_market;
        let position = market
            .iter()
            .position(|listed| *listed == improvement)
            .expect("the improvement starts in the market");
        market.remove(position);
        game.public.players[0].improvements.push(improvement);
    }

    #[test]
    fn e062_engine_play_is_gated_and_lands_in_the_played_area() {
        let mut game = live_game();
        let id = CARD.to_owned();
        put_three_occupations_in_play(&mut game);
        let food_before = game.public.players[0].supply.food;
        let grain_before = game.public.players[0].supply.grain;
        assert_eq!(
            game.public.players[0].played_cards.len(),
            3,
            "the printed occupation minimum is now met"
        );

        // Three occupations in play, no baking improvement: refused, untouched.
        // The message is pinned so the refusal cannot come from an unrelated rule
        // (a full space, a wrong kind) that would make this assertion vacuous.
        let rejected = game
            .apply(play_minor(&id))
            .expect_err("E062 needs both printed halves before it can be played");
        assert!(
            rejected.contains("prerequisites are unmet"),
            "the refusal must be the printed prerequisite gate, got: {rejected}"
        );
        let hand = &game.cards.hands[0];
        assert!(hand.contains(&id), "a refused play leaves the card in hand");
        let refused = &game.public.players[0];
        assert!(
            !refused.played_cards.contains(&id),
            "a refused play must not put E062 in the played area"
        );
        assert_eq!(refused.card_points, 0, "a refused play scores nothing");
        assert_eq!(refused.supply.grain, grain_before, "no bake may happen on its own");

        // The refused apply left the deal untouched, so the hand surgery above is
        // still a legal state in its own right.
        game.validate()
            .expect("valid state before E062 is played");

        // The second printed half now holds too: the play goes through for free.
        grant_baking_improvement(&mut game, Improvement::StoneOven);
        game.apply(play_minor(&id)).expect("E062 play completes");
        let owner = &game.public.players[0];
        assert!(
            owner.improvements.contains(&Improvement::StoneOven)
                && !game.public.improvement_market.contains(&Improvement::StoneOven),
            "the oven must sit on exactly one table, which is what makes the state valid"
        );
        assert!(
            owner.played_cards.contains(&id),
            "the card stays face up in the owner's played area"
        );
        assert!(!game.cards.hands[0].contains(&id), "the played card leaves the hand");
        assert_eq!(owner.supply.food, food_before, "E062 is printed free");
        assert_eq!(owner.supply.grain, grain_before, "playing E062 bakes nothing");
        assert_eq!(owner.card_points, 1, "the printed point is cached once on play");
        game.validate().expect("valid state after playing E062");
    }

    // ---------------- registration ----------------

    #[test]
    fn e062_is_collected_once_and_joins_the_registry_and_pools() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1, "exactly one E062 definition site");
        assert_eq!(collected[0], card_definition());

        let registry = build_default_registry().expect("default registry");
        let registry_entries = registry
            .iter()
            .filter(|entry| entry.external_id == CARD)
            .count();
        assert_eq!(registry_entries, 1, "the default registry holds E062 once");

        let catalog_entries = builtin_implemented_cards()
            .iter()
            .filter(|card| card.id == CARD)
            .count();
        assert_eq!(
            catalog_entries, 1,
            "the builtin implemented catalog must carry E062 once too"
        );

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("E062 must be dealt");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty(), "no cost in the dealt pool either");
            assert_eq!(card.points, 1);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- fail-closed guard for the unwired half ----------------

    #[test]
    fn e062_declares_no_effect_until_the_turn_flow_lands() {
        let definition = card_definition();
        let prerequisites_only = definition
            .effects
            .iter()
            .all(|effect| matches!(effect, CardEffect::Prerequisite { .. }));
        assert!(
            prerequisites_only,
            "E062's effect half has no vocabulary yet, so the definition must not \
             carry an approximated CardEffect"
        );

        let spec = spec();
        let review = &spec["review"];
        assert_eq!(
            review["status"], "needs_resolution",
            "E062 stays needs_resolution while V01/V02/V05 are open"
        );
        assert_eq!(review["implementation_status"], "in_progress");
        let unresolved = string_array(&review["unresolved_fields"]);
        assert_eq!(unresolved.len(), 3, "V01, V02 and V05 stay recorded");
        let v01 = unresolved.iter().any(|entry| entry.starts_with("V01"));
        assert!(v01, "the before_worker_placement trigger blocker must stay recorded");
        let v02 = unresolved.iter().any(|entry| entry.starts_with("V02"));
        assert!(v02, "the unplaced-person predicate blocker must stay recorded");
        let v05 = unresolved.iter().any(|entry| entry.starts_with("V05"));
        assert!(v05, "the replace_action turn-flow blocker must stay recorded");

        // The decided semantics of the unwired half live in the shared helpers;
        // assert them here so this definition and those predicates cannot drift
        // apart while the engine wiring is missing.
        use crate::hard_cluster_6_ops::{
            e062_all_players_have_unplaced_person, e062_play_prerequisites_met,
        };
        assert!(e062_play_prerequisites_met(3, true));
        assert!(!e062_play_prerequisites_met(2, true));
        assert!(!e062_play_prerequisites_met(3, false));
        assert!(e062_all_players_have_unplaced_person(&[1, 1, 1]));
        assert!(
            !e062_all_players_have_unplaced_person(&[1, 0]),
            "E062-not-all: one player with nobody left cancels the option"
        );
        assert!(!e062_all_players_have_unplaced_person(&[]));
    }
}
