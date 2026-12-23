// B029 料理教室 (Cookery Lesson) - per-card definition (Issue #2870, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「同じ手番中に、アクションスペース「授業」と:鍋:進歩を両方とも使うたびに、
//     ボーナス1点を得る。(:鍋:進歩を使うとは、家畜を食料にする、パンを焼くなど)」
// English printing (BGG thread 3547441 quoting the card): "Each time you use a
// Lesson action space and a cooking improvement on the same turn, you get 1
// bonus point."
//
// Cost: 2 food (ledger `food:2`, spec play.cost), no prerequisite, 0 printed
// points, stays in the played area.
//
// 台帳と仕様JSONの食い違いと確定 (印刷本文での確認):
// - 仕様JSON (data/bga-card-specs/B029.json) の effects[0].notes は対象を
//   "Major Improvement (pot symbol)" と書く。
// - 台帳 card_text (印刷本文) は「:鍋:進歩」と大小を限定しない。印刷本文自身の
//   括弧書き定義「:鍋:進歩を使うとは、家畜を食料にする、パンを焼くなど」は
//   機能定義であり、鍋マークを持つ進歩 (大進歩・小進歩の両方) の調理変換を指す。
//   docs/rule-decisions.md の C053 調理上手の確定記録 (796行目) も「調理アイコン
//   (鍋マーク) を持つ進歩」に A060 東洋かまど等の調理小進歩を含めている。
// - 台帳card_textを正とする本プロジェクト方針に従い、実装は「鍋進歩の使用」を
//   大小進歩を問わない機能定義で受ける。現行エンジンで調理に使える進歩は基本の
//   かまど系4種 (暖炉2種・調理場2種) と窯2種のみで、カード由来の調理小進歩
//   (A060 東洋かまど・D059 掘り土窯・E063 鉄窯・E064 簡易窯) は未実装のため
//   対象外 (A101 調理器具商に記録済みの「対象集合が実装で狭い」制限と同じ)。
//   それらが実装された時点で、その調理変換経路から
//   `cookery_lesson_note_pot_improvement_use` を呼べば対象に加わる。
//
// Mechanism (the D056 屠畜場 pattern): the printed definition carries no
// vocabulary effect (`effects: vec![]`); the engine records both halves of the
// same-turn pair and awards once per turn.
// - Lessons half: `Game::commit_worker_placement` records a worker placement
//   on Space::Lessons / Space::ExtraLessons. The printed 「授業」 covers every
//   Lessons space, matching the C131 個人教師 reading recorded in
//   docs/rule-decisions.md (1308行目: 基本・3+/4人用のいずれかの授業スペース).
// - Pot-improvement half: every cooking-conversion route records the use —
//   `FreeAction::CookAnimal` (anytime animal cook), `FreeAction::ConvertCrop`
//   with a vegetable converted at rate > 1 (raw vegetables convert 1:1 without
//   a cooking improvement, so the rate proves the fireplace/hearth was used),
//   bread baking (`bake_allocated`, the single conversion choke point behind
//   sow/buy/renovate details, granted bake actions and the round-end bake),
//   accommodating market/bred animals by cooking (`place_animals`
//   `plan.cook`), and paying an animal play cost by cooking
//   (`pay_animal_play_cost`). The free-action routes are scoped to the owner's
//   own work-turn window (`current_action_window`), so an out-of-turn cook —
//   validation permits actor != active_player — can never complete the pair.
// - Turn scoping: `Player::cookery_lesson_turn` (all-false serializes as
//   absent, so B029-less games keep their exact state hash) is cleared at
//   every turn advance (`next_worker_or_round`), at `start_round`, and when
//   the work phase ends (`prepare_pre_harvest`). The harvest is not part of
//   any player's turn (2016 Lookout rules), so feeding-phase cooking and the
//   round-end bake can never combine with a stale Lessons flag.
// - Award: once per turn (`awarded` guard — the Lessons space is used once per
//   turn, so the printed pair completes at most once), into
//   `Player::bonus_points` (the B132 地主 pattern; printed `card_points` stays
//   the sum of played cards' printed points).
//
// Per-turn state design reference (well-known OSS official documentation):
// boardgame.io — Turn Order (official docs): turn-scoped state such as
// `ctx.turn` / `currentPlayer` is advanced by the framework's endTurn event,
// so per-turn bookkeeping resets on the turn boundary rather than being
// hand-managed per move (https://boardgame.io/documentation/turn-order.html,
// https://boardgame.io/documentation/events.html). This engine's
// `next_worker_or_round` is the same boundary; the B029 flags reset exactly
// there.
//
// Sources: ledger card_text row B029 (source_url
// https://agricola.cloudfree.jp/?p=3228, checked 2026-11-09; eligibility_basis
// consul_dirigens_rule, official rules
// https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf),
// the spec JSON data/bga-card-specs/B029.json, and the precedents recorded in
// docs/rule-decisions.md (C131 Lessons spaces, C053 cooking conversions).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B029 料理教室 (Cookery Lesson).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B029".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        // D056 屠畜場 pattern: the grant is applied at the engine's
        // cooking-conversion and placement-commit sites (see the file header),
        // so the printed definition carries no vocabulary effect.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, AnimalLocation, Detail, FreeAction};
    use crate::model::{
        pasture_border, Animal, Config, Game, Good, Improvement, Pasture, Player, RoundCard, Space,
        Tile,
    };
    use crate::special_rule_cards_ops::{
        cookery_lesson_note_lessons_use, cookery_lesson_note_pot_improvement_use,
        cookery_lesson_turn_activity,
    };

    /// A plain zero-cost, prerequisite-free scenario occupation: playable on
    /// the Lessons space for a 0-food fee (no occupation played yet in these
    /// scenarios) without depending on the real deal pool's contents.
    fn scenario_occupation(id: &str) -> CardDefinition {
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

    /// A plain zero-cost scenario minor improvement filler.
    fn scenario_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn definition_for(id: &str) -> CardDefinition {
        if id == "B029" {
            card_definition()
        // The marker sits mid-id (`B029_SCEN_OCC_{seat}_{offset}`), so a
        // suffix match would never fire and every filler would fall through
        // to the minor-improvement constructor, failing CardSet::validate's
        // seven-occupations-per-player minimum.
        } else if id.contains("_OCC") {
            scenario_occupation(id)
        } else {
            scenario_minor(id)
        }
    }

    /// Seven occupations and seven minors per seat, with B029 replacing one
    /// of seat 0's minors (`CardState::from_hands` demands the exact 7+7
    /// counts; the a003 scenario harness shape). The synthetic fillers keep
    /// the setup independent of the real deal pool, and every scenario
    /// occupation is zero-cost and prerequisite-free, so
    /// `playable_occupation` finds one in either seat's hand. B029 itself is
    /// the real `card_definition()`, and the improvements / round cards the
    /// scenarios use are engine-level, so the B029 wiring is exercised
    /// against the production engine.
    fn b029_game(seed: u64) -> Game {
        let mut hands = vec![Vec::new(); 2];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(format!("B029_SCEN_OCC_{seat}_{offset}"));
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                if seat == 0 && offset == 0 {
                    hand.push("B029".to_owned());
                } else {
                    hand.push(format!("B029_SCEN_MIN_{seat}_{offset}"));
                }
            }
        }
        let mut definitions = Vec::new();
        for hand in &hands {
            for id in hand {
                definitions.push(definition_for(id));
            }
        }
        let set = CardSet { definitions };
        set.validate(2)
            .expect("the B029 scenario set must validate");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("game setup")
    }

    /// Places `card_id` directly into `player`'s played area, removing it from
    /// whichever zone holds it (the tests/d056_slaughterhouse.rs idiom) so the
    /// scenario tests do not have to spend a work turn on playing B029.
    fn give_played_card(game: &mut Game, player: usize, card_id: &str) {
        for hand in &mut game.cards.hands {
            if let Some(pos) = hand.iter().position(|id| id == card_id) {
                hand.remove(pos);
                break;
            }
        }
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
        }
        let p = &mut game.public.players[player];
        p.played_cards.push(card_id.to_string());
    }

    /// Moves a major improvement from the market to a player, keeping the
    /// "exactly one physical copy" invariant of `Game::validate`.
    fn give_improvement(game: &mut Game, player: usize, item: Improvement) {
        let index = game
            .public
            .improvement_market
            .iter()
            .position(|&entry| entry == item)
            .expect("improvement starts in the market");
        game.public.improvement_market.remove(index);
        game.public.players[player].improvements.push(item);
    }

    /// One fenced two-cell pasture on the given farmyard cells.
    fn add_pasture(
        game: &mut Game,
        player: usize,
        id: u8,
        cells: &[usize],
        animal: Option<Animal>,
        quantity: u32,
    ) {
        let p = &mut game.public.players[player];
        for &cell in cells {
            p.farm[cell].tile = Tile::Pasture { id };
        }
        p.fences.extend(pasture_border(cells));
        p.pastures.push(Pasture {
            id,
            cells: cells.to_vec(),
            animal,
            quantity,
        });
    }

    /// The first zero-cost, prerequisite-free occupation in `player`'s hand,
    /// playable on the Lessons space for a 0-food fee (no occupation played
    /// yet in these scenarios).
    fn playable_occupation(game: &Game, player: usize) -> String {
        game.cards.hands[player]
            .iter()
            .find(|id| {
                game.card_set.definition(id).is_some_and(|card| {
                    card.kind == CardKind::Occupation
                        && card.cost.is_empty()
                        && card.effects.iter().all(|effect| {
                            !matches!(effect, crate::cards::CardEffect::Prerequisite { .. })
                        })
                })
            })
            .cloned()
            .expect("hand holds a playable occupation")
    }

    /// Cooks 1 sheep from pasture 0 with the fireplace during the owner's
    /// current work turn.
    fn cook_one_sheep(game: &mut Game, owner: usize) {
        game.apply_free(
            owner,
            FreeAction::CookAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Pasture(0),
                quantity: 1,
            },
        )
        .expect("anytime cook with a fireplace");
    }

    /// Reveal a round card in the current round without touching the rest of
    /// the deck (the tests/d056_slaughterhouse.rs setup idiom) so the bake
    /// scenario can place a worker on the Sow space in round 1.
    fn reveal(game: &mut Game, target: RoundCard) {
        if game.public.revealed.contains(&target) {
            return;
        }
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == target)
            .expect("card is still hidden");
        let swap = game.public.revealed.len() - 1;
        let displaced = game.public.revealed[swap];
        game.public.revealed[swap] = target;
        game.hidden_round_deck[index] = displaced;
    }

    /// Seat 1 absorbs a neutral placement so the turn returns to seat 0.
    fn fill_seat_1(game: &mut Game) {
        let seat = game.public.active_player;
        assert_eq!(seat, 1, "filler runs on seat 1's turn");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 takes Fishing");
    }

    /* ------------------------------------------------------- definition */

    #[test]
    fn b029_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B029");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 2)]);
        assert_eq!(definition.points, 0);
        assert!(
            definition.effects.is_empty(),
            "the grant is applied at the engine cooking-conversion and placement sites"
        );
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    #[test]
    fn b029_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the pool through all_per_card_definitions().
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B029"));
    }

    /* ------------------------------------------------- helper-level pair */

    #[test]
    fn b029_awards_once_when_the_pair_completes_in_either_order() {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("B029".into());
        owner.played_cards.push("A003".into());

        cookery_lesson_note_pot_improvement_use(&mut owner);
        assert_eq!(owner.bonus_points, 0, "cooking alone never awards");
        assert!(cookery_lesson_turn_activity(&owner).used_pot_improvement);

        cookery_lesson_note_lessons_use(&mut owner);
        assert_eq!(owner.bonus_points, 1, "the pair completes: 1 bonus point");
        assert!(cookery_lesson_turn_activity(&owner).awarded);
    }

    #[test]
    fn b029_awards_at_most_once_per_turn() {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("B029".into());

        cookery_lesson_note_lessons_use(&mut owner);
        cookery_lesson_note_pot_improvement_use(&mut owner);
        assert_eq!(owner.bonus_points, 1);
        // A second conversion in the same turn does not repeat the grant: the
        // Lessons space is used once per turn, so the printed pair completes
        // once.
        cookery_lesson_note_pot_improvement_use(&mut owner);
        assert_eq!(owner.bonus_points, 1);
        cookery_lesson_note_lessons_use(&mut owner);
        assert_eq!(owner.bonus_points, 1);
    }

    #[test]
    fn b029_never_triggers_for_players_without_the_card() {
        let mut other = Player::new(1, 0);
        other.played_cards.push("A003".into());
        cookery_lesson_note_lessons_use(&mut other);
        cookery_lesson_note_pot_improvement_use(&mut other);
        assert_eq!(other.bonus_points, 0);
        assert!(!cookery_lesson_turn_activity(&other).used_lessons);
        assert!(!cookery_lesson_turn_activity(&other).used_pot_improvement);
    }

    /* -------------------------------------------------- engine scenarios */

    #[test]
    fn b029_same_turn_cook_then_lessons_awards_one_bonus_point() {
        let mut game = b029_game(11);
        let owner = game.public.active_player;
        assert_eq!(owner, 0);
        give_played_card(&mut game, owner, "B029");
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);

        // Same work turn: cook 1 sheep with the fireplace (before work), then
        // place the worker on the Lessons space and play an occupation.
        cook_one_sheep(&mut game, owner);
        assert_eq!(
            game.public.players[owner].bonus_points, 0,
            "cooking alone never awards"
        );
        let occupation = playable_occupation(&game, owner);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occupation,
            },
        })
        .expect("Lessons placement with a playable occupation");
        assert_eq!(
            game.public.players[owner].bonus_points, 1,
            "cook + Lessons in the same turn grants the printed bonus point"
        );
        let activity = cookery_lesson_turn_activity(&game.public.players[owner]);
        assert!(activity.used_lessons && activity.used_pot_improvement && activity.awarded);
    }

    #[test]
    fn b029_lessons_only_never_awards() {
        let mut game = b029_game(12);
        let owner = game.public.active_player;
        give_played_card(&mut game, owner, "B029");
        let occupation = playable_occupation(&game, owner);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occupation,
            },
        })
        .expect("Lessons placement");
        assert_eq!(
            game.public.players[owner].bonus_points, 0,
            "the Lessons half alone grants nothing"
        );
    }

    #[test]
    fn b029_cooking_alone_never_awards() {
        let mut game = b029_game(13);
        let owner = game.public.active_player;
        give_played_card(&mut game, owner, "B029");
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);
        cook_one_sheep(&mut game, owner);
        cook_one_sheep(&mut game, owner);
        assert_eq!(
            game.public.players[owner].bonus_points, 0,
            "the cooking half alone grants nothing"
        );
    }

    #[test]
    fn b029_pair_cannot_span_two_turns() {
        let mut game = b029_game(14);
        let owner = game.public.active_player;
        give_played_card(&mut game, owner, "B029");
        give_improvement(&mut game, owner, Improvement::Fireplace2);
        add_pasture(&mut game, owner, 0, &[2, 3], Some(Animal::Sheep), 2);

        // Turn 1 (seat 0): cook, then take a neutral placement.
        cook_one_sheep(&mut game, owner);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 takes Day Laborer");
        // Turn 2 (seat 1): neutral filler.
        fill_seat_1(&mut game);
        // Turn 3 (seat 0): a new work turn — the per-turn flags were cleared
        // when the turn advanced back to seat 0, so the Lessons placement
        // cannot pair with turn 1's cook.
        assert_eq!(
            cookery_lesson_turn_activity(&game.public.players[owner]),
            crate::model::CookeryLessonTurnActivity::default(),
            "the turn boundary cleared the previous turn's activity"
        );
        let occupation = playable_occupation(&game, owner);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occupation,
            },
        })
        .expect("Lessons placement on the later turn");
        assert_eq!(
            game.public.players[owner].bonus_points, 0,
            "the printed 「同じ手番中に」 pair never spans turns"
        );
    }

    #[test]
    fn b029_out_of_turn_cook_is_never_recorded() {
        let mut game = b029_game(15);
        let owner = game.public.active_player;
        let other = 1 - owner;
        give_played_card(&mut game, other, "B029");
        give_improvement(&mut game, other, Improvement::Fireplace2);
        add_pasture(&mut game, other, 0, &[2, 3], Some(Animal::Sheep), 2);

        // Validation permits free actions out of turn, but the pot-improvement
        // record is scoped to the owner's own work-turn window: seat 1 cooks
        // while seat 0 is active and the pair never starts.
        cook_one_sheep(&mut game, other);
        assert_eq!(
            cookery_lesson_turn_activity(&game.public.players[other]),
            crate::model::CookeryLessonTurnActivity::default(),
            "an out-of-turn cook leaves no activity"
        );

        // Seat 1's own turn: Lessons placement only — still no pair.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 takes Day Laborer");
        let occupation = playable_occupation(&game, other);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: occupation,
            },
        })
        .expect("seat 1 places on Lessons");
        assert_eq!(game.public.players[other].bonus_points, 0);
    }

    #[test]
    fn b029_baking_bread_records_the_pot_improvement_half() {
        let mut game = b029_game(16);
        let owner = game.public.active_player;
        give_played_card(&mut game, owner, "B029");
        give_improvement(&mut game, owner, Improvement::ClayOven);
        game.public.players[owner].supply.grain = 2;
        reveal(&mut game, RoundCard::GrainUtilization);

        // The Sow space accepts a bake-only action (Grain Utilization /
        // まきばとパン焼き): baking 1 grain with the clay oven is the printed
        // 「パンを焼く」 use of a pot improvement.
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("bake-only sow action");
        let activity = cookery_lesson_turn_activity(&game.public.players[owner]);
        assert!(
            activity.used_pot_improvement,
            "baking bread records the pot-improvement half"
        );
        assert_eq!(
            game.public.players[owner].bonus_points, 0,
            "no Lessons use this turn, so no award"
        );
    }

    #[test]
    fn b029_default_activity_stays_out_of_serialized_state() {
        // An all-false activity serializes as absent so games without B029
        // activity keep their exact LOG_VERSION=5 state hash.
        let player = Player::new(0, 0);
        let json = serde_json::to_string(&player).expect("player serializes");
        assert!(
            !json.contains("cookery_lesson_turn"),
            "the default activity must not appear in serialized state"
        );
        let mut active = Player::new(0, 0);
        active.played_cards.push("B029".into());
        cookery_lesson_note_pot_improvement_use(&mut active);
        let json = serde_json::to_string(&active).expect("player serializes");
        assert!(
            json.contains("cookery_lesson_turn"),
            "recorded activity round-trips through saves"
        );
    }

    /// Compile-time guard that the definition joins the default two-player
    /// card set (B029 is eligible in 2/3/4-player games per the ledger).
    #[test]
    fn b029_is_part_of_the_default_pool() {
        let set: CardSet = card_set_for_game(2, true);
        let card = set.definition("B029").expect("B029 in the pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 0);
    }
}
