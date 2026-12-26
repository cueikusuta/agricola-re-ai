// C137 炭焼き (Charcoal Burner) - per-card definition (Issue #3335).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C137 `card_text`):
//   いずれかのプレイヤー（あなたも含む）が:パン:進歩を出すもしくは建設するたび、
//   あなたは木材1と食料1を得る。
// Each time ANY player (the owner included) plays a minor improvement or
// builds a major improvement that is a BAKING improvement, the owner gains
// 1 wood and 1 food.
//
// Cost: none. Printed points: 0. Post-play: played_area.
// Spec: data/bga-card-specs/C137.json (review.status `bga_checked`,
// `unresolved_fields` empty, review.implementation_status left at
// `not_started` because the base ledger row is out of this Issue's scope and
// the ledger/spec pair must stay identical - the same treatment E156 粘土坑所有者
// gets). Test contract: data/bga-card-tests/C137.json.
//
// MECHANISM (the E156 粘土坑所有者 pattern): the printed definition carries no
// vocabulary effect (`effects: vec![]`) because the existing `CardEffect`
// vocabulary cannot express "another player's improvement play/build" with a
// baking-improvement filter. The reaction is wired at the engine's improvement
// play/build sites through two helpers in `crate::card_events`:
// - `trigger_charcoal_burner_for_major`: every major build funnel reports the
//   built `Improvement`, so the category check is a typed match
//   (`predicate_expr::is_baking_major_improvement`).
// - `trigger_charcoal_burner_for_minor`: `dispatch_play*` reports the played
//   card id for every minor/multi-type play, so the category check is the
//   documented id list `BAKING_NON_MAJOR_IMPROVEMENTS` below.
// Unlike E156 the OWNER's own improvement fires the owner (printed
// 「あなたも含む」), so the scan covers every seat and grants 1 wood + 1 food
// per copy of C137 in that seat's played area. The grant is unconditional and
// uncapped (printed 「たびに」), exactly like the E156/E144 reaction grants.
//
// BAKING-IMPROVEMENT CATEGORY (「:パン:進歩」)
// - Official: the 2016 revised-edition rule book (Lookout) says improvements
//   that allow baking bread carry the Bake Bread symbol at the bottom right and
//   names the two Fireplaces, the two Cooking Hearths and the Clay/Stone Ovens
//   (base rule book, Major Improvements; English text as mirrored at
//   https://www.boardgamesbot.com/assets/games-library/agricola-revised-edition/manual_eng.pdf,
//   accessed 2026-12-26). The official Appendix (section 3 Major Improvements,
//   section 6 Grain Utilization,
//   https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf,
//   accessed 2026-12-26) repeats the grain->food rates: Fireplace 2, Cooking
//   Hearth 3, Clay Oven 5 (exactly 1 grain), Stone Oven 4 (up to 2 grain).
//   Neither official document enumerates the *minor* improvements that carry
//   the symbol, and the printed symbol is not part of any data file in this
//   repository (the V04 `counts_as_baking_improvement` gap recorded in
//   data/bga-card-specs/E063.json and E064.json).
// - Unofficial, cross-checked (accessed 2026-12-26):
//   * BGA wiki C137 page https://agricola.cloudfree.jp/?p=2952 (updated
//     2024-10-10) enumerates the cards that trigger the reaction: the two
//     Fireplaces, the two Cooking Hearths, Clay Oven, Stone Oven, 簡易窯 E064,
//     鉄窯 E063, 東洋かまど A060, 掘り土窯 D059 and 焼き菓子教室 D064; the same
//     page states explicitly that パン焼き天板 A030 is NOT a baking improvement
//     and does not trigger. Page is fan-maintained, not official.
//   * A060/D059/E063/E064/D064 each print their own 「パンを焼く」 grain->food
//     rate in the ledger `card_text` (A060/D059/D064: 1 grain -> 2 food; E064:
//     1 grain -> 3 food; E063: 1 grain -> 6 food), which is the rule book's
//     "allows you to bake bread" capability; E063/E064 additionally record
//     `counts_as_baking_improvement: true` in their spec JSONs.
//   * A030 パン焼き天板 and C061 ビールジョッキ only *modify* a Bake Bread action
//     (both print "use this once per Bake Bread action" style conversions and
//     the C061 wiki page https://agricola.cloudfree.jp/?p=3028 groups itself
//     with A030), so they stay out of the list. A061 箕 explicitly says its
//     conversion "is not a Bake Bread action".
//   * Agricola Norge compendium (unofficial tournament compendium whose rulings
//     are partly based on author/publisher clarifications,
//     https://agricola.no/wp-content/uploads/2024/07/compendium.pdf, accessed
//     2026-12-26) reads: "You receive 1 food and 1 wood whenever any player
//     (including you) builds a baking improvement with a 'baking' symbol" and
//     adds "You also receive the food and wood when an improvement is upgraded
//     to a baking improvement" (the Fireplace -> Cooking Hearth exchange is a
//     build, matching the 2026-12-22 D080 printed-cost ruling in
//     docs/rule-decisions.md).
//   * BGG thread "C137 Charcoal Burner question"
//     https://boardgamegeek.com/thread/2327072 (posts 2019-12-08/09): "plays or
//     builds" means the improvement's initial entry into play, NOT every later
//     use of it (baking bread with an owned oven does not re-trigger).
//   * BGA bug report #129478 https://cs.boardgamearena.com/bug?id=129478
//     (filed 2024-07-04) shows the reaction firing when a player *played* the
//     minor improvement 簡易窯 E064.
//   * data/bga-card-specs/C137.json (checked 2026-12-08) plus the Hobby Japan
//     Corbarius deck errata https://hobbyjapan.co.jp/game/?p=19628 confirm the
//     "出すもしくは建設する" (play or build) wording.
// - Ambiguity that the informal sources do not settle: which additional minor
//   improvements from decks outside the enumerated set would carry the symbol.
//   The implementation therefore uses the enumerated, cross-checked list only
//   and does not guess; widening the list is a V04 vocabulary task (register the
//   per-card bake capability) rather than a change to C137's printed rule.
//
// The D027 再教育 major swap is an exchange, not a build (D080 precedent), so
// it never fires this reaction; the swap path has no build hook.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::{Good, Player};

/// External id of this card.
pub const CARD_ID: &str = "C137";

/// Minor/multi-type improvements that carry the Bake Bread symbol and can be
/// played from hand, i.e. the non-major half of the category documented in the
/// file header. Multi-type improvements are playable from hand as a minor
/// improvement, so they ride the same play-time hook.
///
/// A060 東洋かまど / D059 掘り土窯 / D064 焼き菓子教室 / E063 鉄窯 / E064 簡易窯:
/// every one prints its own 「パンを焼く」 grain -> food rate, and the BGA wiki
/// C137 page enumerates exactly these five (plus the six major improvements).
pub const BAKING_NON_MAJOR_IMPROVEMENTS: [&str; 5] = ["A060", "D059", "D064", "E063", "E064"];

/// Returns the CardDefinition for C137 炭焼き (Charcoal Burner).
///
/// No `CardEffect`: the reaction is card-specific engine wiring (see the file
/// header) and the definition stays a plain occupation with no cost, no
/// prerequisite and 0 printed points.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// `true` when the played minor/multi-type improvement bears the Bake Bread
/// symbol (see [`BAKING_NON_MAJOR_IMPROVEMENTS`]).
pub fn is_baking_non_major_improvement(card_id: &str) -> bool {
    BAKING_NON_MAJOR_IMPROVEMENTS.contains(&card_id)
}

/// Grant 1 wood and 1 food to every seat holding C137 in its played area.
///
/// The printed text includes the owner's own improvements (「あなたも含む」), so
/// every seat is scanned, including the acting one. Each copy grants once per
/// event; the two goods are pre-checked before either is granted so an overflow
/// aborts the call before any good moves.
pub(crate) fn grant_to_owners(players: &mut [Player]) -> Result<(), String> {
    for owner in players {
        let copies = owner
            .played_cards
            .iter()
            .filter(|id| id.as_str() == CARD_ID)
            .count();
        for _ in 0..copies {
            let wood = owner
                .supply
                .get(Good::Wood)
                .checked_add(1)
                .ok_or("resource overflow")?;
            let food = owner
                .supply
                .get(Good::Food)
                .checked_add(1)
                .ok_or("resource overflow")?;
            owner.supply.set(Good::Wood, wood);
            owner.supply.set(Good::Food, food);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{card_definition, is_baking_non_major_improvement, CARD_ID};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, BakeAllocation, Detail, PurchaseMode};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space};
    use crate::registry::{build_default_registry, CardPool};
    use std::collections::BTreeSet;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C137.json"
    ));

    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C137.json"
    ));

    /// Scenario minor carrying a real baking-improvement id (E063 鉄窯 has no
    /// production definition yet, so the id cannot collide with a real card).
    const BAKING_MINOR: &str = "E063";

    /// Scenario minor whose id is deliberately outside the baking list.
    const PLAIN_MINOR: &str = "C137_SCENARIO_PLAIN_MINOR";
    const OCC_PREFIX: &str = "C137_SCENARIO_OCC_";
    const MINOR_PREFIX: &str = "C137_SCENARIO_MIN_";

    fn scenario_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn occupation_filler(index: usize) -> CardDefinition {
        let id = format!("{OCC_PREFIX}{index}");
        CardDefinition {
            use_limit: None,
            id,
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn minor_filler(index: usize) -> CardDefinition {
        let id = format!("{MINOR_PREFIX}{index}");
        CardDefinition {
            use_limit: None,
            id,
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn game_set() -> CardSet {
        let mut definitions = vec![card_definition()];
        definitions.push(scenario_minor(BAKING_MINOR));
        definitions.push(scenario_minor(PLAIN_MINOR));
        for index in 0..14 {
            definitions.push(occupation_filler(index));
        }
        for index in 0..12 {
            definitions.push(minor_filler(index));
        }
        let set = CardSet { definitions };
        set.validate(2).expect("the set must validate");
        set
    }

    fn game_hands() -> Vec<Vec<String>> {
        // Seat 0 keeps both scenario minors in hand so that it can play them on
        // the Major Improvement space; every seat still deals seven of each kind.
        let mut seat0 = vec![BAKING_MINOR.to_string(), PLAIN_MINOR.to_string()];
        for index in 0..7 {
            seat0.push(occupation_filler(index).id);
        }
        for index in 0..5 {
            seat0.push(minor_filler(index).id);
        }
        assert_eq!(seat0.len(), 14, "seat 0 deals seven of each kind");
        let mut seat1 = vec![];
        for index in 7..14 {
            seat1.push(occupation_filler(index).id);
        }
        for index in 5..12 {
            seat1.push(minor_filler(index).id);
        }
        assert_eq!(seat1.len(), 14, "seat 1 deals seven of each kind");
        vec![seat0, seat1]
    }

    fn new_game() -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 137,
                additional_action_space_enabled: false,
            },
            game_set(),
            game_hands(),
            0,
        )
        .expect("the C137 scenario game must set up")
    }

    /// The scenario hands deal only SCENARIO_*/E063 cards, so C137 sits in
    /// `undealt`. Move it (never duplicate) so the location partition invariant
    /// holds; C137 prints 0 points, so nothing is re-scored.
    fn seat_played_card(game: &mut Game, player: usize, card_id: &str) {
        let undealt = &mut game.cards.undealt;
        let pos = undealt.iter().position(|id| id.as_str() == card_id);
        let pos = pos.expect("C137 must sit in undealt");
        undealt.remove(pos);
        let played = &mut game.public.players[player].played_cards;
        played.push(card_id.to_string());
    }

    /// Reveal a round card in the current round without touching the rest of
    /// the deck, so `available_spaces()` agrees with `validate()`.
    fn reveal_stage_one(game: &mut Game, target: RoundCard) {
        let revealed = &mut game.public.revealed;
        if revealed.contains(&target) {
            return;
        }
        let deck = &mut game.hidden_round_deck;
        let pos = deck.iter().position(|card| *card == target);
        let pos = pos.expect("the round card must still be hidden");
        let last = revealed.len() - 1;
        deck[pos] = revealed[last];
        revealed[last] = target;
    }

    /// Move a major improvement from the market to a player, keeping the
    /// "exactly one physical copy" invariant of `Game::validate`.
    fn give_improvement(game: &mut Game, player: usize, item: Improvement) {
        let market = &mut game.public.improvement_market;
        let pos = market.iter().position(|entry| *entry == item);
        let pos = pos.expect("the improvement starts in the market");
        market.remove(pos);
        let cards = &mut game.public.players[player].improvements;
        cards.push(item);
    }

    fn play_minor(game: &mut Game, card_id: &str) {
        reveal_stage_one(game, RoundCard::MajorImprovement);
        let card_id = card_id.to_string();
        let detail = Detail::PlayMinor { card_id };
        let action = Action {
            space: Space::MajorImprovement,
            detail,
        };
        game.apply(action).expect("the minor play must succeed");
    }

    fn buy_major(game: &mut Game, improvement: Improvement) {
        reveal_stage_one(game, RoundCard::MajorImprovement);
        let detail = Detail::Buy {
            improvement,
            instant_bake: 0,
        };
        let action = Action {
            space: Space::MajorImprovement,
            detail,
        };
        game.apply(action).expect("the major build must succeed");
    }

    fn supplies(game: &Game, seat: usize) -> (u32, u32) {
        let supply = &game.public.players[seat].supply;
        (supply.get(Good::Wood), supply.get(Good::Food))
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c137_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD_ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none(), "every occurrence fires");
        assert!(definition.effects.is_empty(), "card-specific engine wiring");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "炭焼き");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"].as_i64(), Some(0));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement");
        let conditions = effect["conditions"].as_array().expect("conditions");
        let mut predicates = BTreeSet::new();
        for condition in conditions {
            let predicate = condition["predicate"].as_str().unwrap_or("");
            predicates.insert(predicate);
        }
        assert!(predicates.contains("any_player"));
        assert!(predicates.contains("improvement_is_baking"));
        let steps = effect["steps"].as_array().expect("steps");
        assert_eq!(steps[0]["params"]["good"], "wood");
        assert_eq!(steps[0]["params"]["amount"].as_u64(), Some(1));
        assert_eq!(steps[1]["params"]["good"], "food");
        assert_eq!(steps[1]["params"]["amount"].as_u64(), Some(1));
        // The base ledger row is out of this Issue's scope, so the ledger/spec
        // pair stays `not_started` (the E156 粘土坑所有者 treatment).
        assert_eq!(spec["review"]["implementation_status"], "not_started");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("contract");
        let cases = contract["cases"].as_array().expect("contract cases");
        let mut ids = BTreeSet::new();
        for case in cases {
            let id = case["id"].as_str().unwrap_or("");
            ids.insert(id);
        }
        assert_eq!(ids.len(), 3);
        assert!(ids.contains("C137-normal"));
        assert!(ids.contains("C137-including-you"));
        assert!(ids.contains("C137-timing-pending"));
    }

    #[test]
    fn c137_baking_category_matches_the_documented_symbol_list() {
        // The six major improvements that bake bread (rule book p.9-10 plus
        // appendix section 3) are what the shared predicate accepts.
        let major = crate::predicate_expr::is_baking_major_improvement;
        assert!(major(Improvement::Fireplace2));
        assert!(major(Improvement::Fireplace3));
        assert!(major(Improvement::Hearth4));
        assert!(major(Improvement::Hearth5));
        assert!(major(Improvement::ClayOven));
        assert!(major(Improvement::StoneOven));
        // Non-baking majors never fire.
        assert!(!major(Improvement::Well));
        assert!(!major(Improvement::Joinery));
        assert!(!major(Improvement::Pottery));
        assert!(!major(Improvement::Basketry));
        // Non-major half: the enumerated minor/multi-type baking improvements.
        assert!(is_baking_non_major_improvement("A060"));
        assert!(is_baking_non_major_improvement("D059"));
        assert!(is_baking_non_major_improvement("D064"));
        assert!(is_baking_non_major_improvement("E063"));
        assert!(is_baking_non_major_improvement("E064"));
        // Bake-action modifiers without a printed bake slot stay out: the BGA
        // wiki C137 page excludes A030, C061 groups itself with A030, A061
        // states its conversion is not a Bake Bread action, and E062 only
        // grants a Bake Bread action.
        assert!(!is_baking_non_major_improvement("A030"));
        assert!(!is_baking_non_major_improvement("C061"));
        assert!(!is_baking_non_major_improvement("A061"));
        assert!(!is_baking_non_major_improvement("B067"));
        assert!(!is_baking_non_major_improvement("D066"));
        assert!(!is_baking_non_major_improvement("E062"));
        assert!(!is_baking_non_major_improvement(CARD_ID));
        assert!(!is_baking_non_major_improvement(""));
    }

    #[test]
    fn c137_is_collected_registered_and_pooled_at_three_and_four_players_only() {
        let collected = all_per_card_definitions();
        let count = collected.iter().filter(|card| card.id == CARD_ID).count();
        assert_eq!(count, 1, "C137 is collected once");
        let found = collected.into_iter().find(|card| card.id == CARD_ID);
        let found = found.expect("C137 must join the per-card pool");
        assert_eq!(found, card_definition());

        let registry = build_default_registry().expect("registry builds");
        let entry = registry.get_by_external(CARD_ID);
        let entry = entry.expect("C137 must be registered");
        use crate::card_pool::Eligibility;
        // The ledger row records eligible_2 = no, eligible_3/4 = yes.
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);

        let card_id = registry.card_id(CARD_ID).expect("C137 registry id");
        assert!(!CardPool::new(&registry, 2).contains(card_id));
        assert!(CardPool::new(&registry, 3).contains(card_id));
        assert!(CardPool::new(&registry, 4).contains(card_id));
        let pool2 = card_set_for_game(2, true);
        assert!(pool2.definition(CARD_ID).is_none(), "not a two-player card");
        let pool3 = card_set_for_game(3, true);
        assert!(pool3.definition(CARD_ID).is_some());
        let pool4 = card_set_for_game(4, true);
        assert!(pool4.definition(CARD_ID).is_some());
    }

    /// Supply delta (wood, food) between two snapshots.
    fn delta(before: (u32, u32), after: (u32, u32)) -> (i64, i64) {
        (
            i64::from(after.0) - i64::from(before.0),
            i64::from(after.1) - i64::from(before.1),
        )
    }

    /// Assert the (wood, food) delta the reaction created between two snapshots.
    fn assert_delta(before: (u32, u32), after: (u32, u32), expected: (i64, i64)) {
        assert_eq!(delta(before, after), expected);
    }

    // ---------------- engine wiring ----------------

    #[test]
    fn c137_other_players_baking_major_grants_wood_and_food() {
        // C137-normal: another seat builds a baking major while seat 1 holds C137.
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        game.public.players[0].supply.set(Good::Clay, 4);
        let owner_before = supplies(&game, 1);
        let actor_before = supplies(&game, 0);
        buy_major(&mut game, Improvement::Fireplace2);
        let built = &game.public.players[0].improvements;
        assert!(built.contains(&Improvement::Fireplace2), "the build landed");
        assert_delta(owner_before, supplies(&game, 1), (1, 1));
        // The builder gains nothing extra: a Fireplace costs clay only.
        assert_delta(actor_before, supplies(&game, 0), (0, 0));
    }

    #[test]
    fn c137_owners_own_baking_major_grants_to_the_owner() {
        // C137-including-you: the printed 「あなたも含む」 covers the own build.
        let mut game = new_game();
        seat_played_card(&mut game, 0, CARD_ID);
        game.public.players[0].supply.set(Good::Clay, 4);
        let owner_before = supplies(&game, 0);
        let other_before = supplies(&game, 1);
        buy_major(&mut game, Improvement::Fireplace2);
        let built = &game.public.players[0].improvements;
        assert!(built.contains(&Improvement::Fireplace2), "the build landed");
        assert_delta(owner_before, supplies(&game, 0), (1, 1));
        assert_delta(other_before, supplies(&game, 1), (0, 0));
    }

    #[test]
    fn c137_non_baking_major_grants_nothing() {
        // C137-timing-pending (resolved): a major without the Bake Bread symbol
        // never fires.
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        {
            let actor = &mut game.public.players[0];
            actor.supply.set(Good::Wood, 1);
            actor.supply.set(Good::Stone, 3);
        }
        let owner_before = supplies(&game, 1);
        buy_major(&mut game, Improvement::Well);
        let built = &game.public.players[0].improvements;
        assert!(built.contains(&Improvement::Well), "the build landed");
        assert_delta(owner_before, supplies(&game, 1), (0, 0));
    }

    #[test]
    fn c137_baking_minor_play_grants_wood_and_food() {
        // A played minor bearing the Bake Bread symbol is a 「進歩を出す」 event
        // (BGA bug #129478: Simple Oven fires the reaction).
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        let owner_before = supplies(&game, 1);
        let actor_before = supplies(&game, 0);
        play_minor(&mut game, BAKING_MINOR);
        let played = &game.public.players[0].played_cards;
        assert!(played.iter().any(|id| id.as_str() == BAKING_MINOR));
        assert_delta(owner_before, supplies(&game, 1), (1, 1));
        // E063 prints no cost, so the player who plays it gains nothing.
        assert_delta(actor_before, supplies(&game, 0), (0, 0));
    }

    #[test]
    fn c137_non_baking_minor_play_grants_nothing() {
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        let owner_before = supplies(&game, 1);
        let actor_before = supplies(&game, 0);
        play_minor(&mut game, PLAIN_MINOR);
        let played = &game.public.players[0].played_cards;
        assert!(played.iter().any(|id| id.as_str() == PLAIN_MINOR));
        assert_delta(owner_before, supplies(&game, 1), (0, 0));
        assert_delta(actor_before, supplies(&game, 0), (0, 0));
    }

    #[test]
    fn c137_using_an_owned_oven_to_bake_does_not_fire_again() {
        // "Plays or builds" is the entry into play, not every use (BGG 2327072).
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        give_improvement(&mut game, 0, Improvement::Fireplace2);
        game.public.players[0].supply.set(Good::Grain, 2);
        reveal_stage_one(&mut game, RoundCard::GrainUtilization);
        let owner_before = supplies(&game, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);
        let allocation = BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1,
        };
        let detail = Detail::SowDetailed {
            plantings: vec![],
            baking: vec![allocation],
        };
        let action = Action {
            space: Space::GrainUtilization,
            detail,
        };
        game.apply(action).expect("baking one grain");
        let baked = game.public.players[0].supply.get(Good::Food) - food_before;
        assert_eq!(baked, 2, "1 grain -> 2 food via the Fireplace");
        assert_delta(owner_before, supplies(&game, 1), (0, 0));
    }

    #[test]
    fn c137_upgrading_a_fireplace_to_a_cooking_hearth_fires() {
        // The Fireplace -> Cooking Hearth exchange builds a major improvement
        // (Norge compendium note; the 2026-12-22 D080 ruling counts it as a build).
        let mut game = new_game();
        seat_played_card(&mut game, 1, CARD_ID);
        give_improvement(&mut game, 0, Improvement::Fireplace2);
        {
            let actor = &mut game.public.players[0];
            actor.supply.set(Good::Clay, 5);
            actor.supply.set(Good::Stone, 2);
        }
        reveal_stage_one(&mut game, RoundCard::MajorImprovement);
        let owner_before = supplies(&game, 1);
        let detail = Detail::BuyWithMode {
            improvement: Improvement::Hearth4,
            instant_baking: vec![],
            mode: PurchaseMode::Exchange(Improvement::Fireplace2),
        };
        let action = Action {
            space: Space::MajorImprovement,
            detail,
        };
        game.apply(action).expect("the exchange must succeed");
        let built = &game.public.players[0].improvements;
        assert!(built.contains(&Improvement::Hearth4), "the upgrade landed");
        assert_delta(owner_before, supplies(&game, 1), (1, 1));
    }
}
