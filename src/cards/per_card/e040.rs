// E040 蜂の彫像 (Bee Statue) - per-card definition (Issue #3598).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect, paraphrased (the verbatim transcription lives only in the
// ledger `card_text` column, AGENTS.md #6): stack one vegetable, one stone, one
// grain, one stone and one grain on this card bottom to top, and take the top
// good each time the owner uses the "Day Laborer" action space.
//
// Cost 2 clay, no prerequisite, no alternative cost, 0 printed points; the
// card stays face up in the owner's played area (ledger row E040, and
// docs/rule-decisions.md Issue #715 keeps minor improvements 010+ in the
// played area).
//
// Sources checked (2026-12-25; AGENTS.md #3). These are my own words; no
// rulebook PDF, card image or card text is added to the repository or the PR.
// - Primary (in-repo operating authority): ledger row E040
//   (`data/bga-card-base-ledger.csv`: cost `clay:2`, prerequisite `none`,
//   printed points `0`) and `data/bga-card-specs/E040.json`
//   (`review.status` = `bga_checked`, `review.unresolved_fields` = []), with the
//   executable contract in `data/bga-card-tests/E040.json` (`E040-normal`,
//   `E040-take`).
// - Official Lookout 2016 revised rules: goods standing on a card are not part
//   of the owner's supply and do not score while they are there (the same
//   Appendix §5/§10 reading `src/cards/per_card/a102.rs` records). E040 is an
//   E-deck (Consul Dirigens) card - `base_2016 = no` in the ledger - so its
//   pile order and trigger come from the card's own printed text; the sources
//   recorded in the spec hold no card-specific official ruling for it.
// - Secondary / unofficial: the BGA Japanese card wiki page for E040
//   (https://agricola.cloudfree.jp/?p=2713, recorded in the spec
//   `bga.references`, checked 2026-11-09) gives the same cost, points and
//   effect; the in-repo card-stack survey (PR #867, ported by PR #1173) lists
//   E040 as an ordered five-good pile (vegetable, stone, grain, stone, grain)
//   whose top good is taken on every Day Laborer use. Both agree with the
//   ledger, so nothing is implemented from an inference of my own: the printed
//   text fixes the order ("bottom to top"), the take is mandatory ("each
//   time"), and the Day Laborer space itself is unchanged.
//
// Mechanism:
// - On play the ordered pile loads through the existing
//   `CardEffect::CardStackLoad` vocabulary: the engine play executor
//   (`Game::load_played_card_stacks`) stores the tokens of
//   `PublicState::card_stacks` bottom to top, so the last listed token (grain)
//   is on top. The order is taken from
//   `crate::e040_bee_statue_ops::E040_STACK_BOTTOM_TO_TOP`, the single source
//   the take logic and its tests already pin (PR #1523), so the definition and
//   the take can never disagree. Piled goods stay outside `Player::supply` and
//   `total_crop`, hence outside end-game scoring.
// - The take has no typed `CardEffect` variant yet: "after I use this specific
//   space, take the top of my own ordered pile" is not expressible with the
//   current vocabulary. The two neighbours are
//   `CardEffect::AfterAnyTakeGainFromCardStack` (any player's take from an
//   accumulation space, unordered multiset) and
//   `AnytimeActionKind::TakeTopFromCardStack` (a voluntary purchase). D126
//   畑の耕作者 records its take half the same way - the definition declares the
//   pile, the engine hook owns the take. For E040 the hook runs from
//   `Game::apply_post_work_card_effects` (`src/engine/card_hooks.rs`) through
//   `crate::e040_bee_statue_ops::on_after_worker_space_e040`, exactly once per
//   Day Laborer use, after the worker placement's After phase and before the
//   placement-completion offers (the D165/D150 slot). Widening the vocabulary
//   stays a separate task (card-worker §3).
// - Registration: build.rs auto-collects this file into
//   `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so
//   the card reaches the registry and `card_set_for_game(players, true)` by the
//   per-card route without a second definition site.

use crate::card_stack::CardStackToken;
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// The printed bottom-to-top pile of E040, reusing the take logic's constant.
/// Popping from the top yields grain, stone, grain, stone, vegetable.
pub fn pile_bottom_to_top() -> Vec<CardStackToken> {
    crate::e040_bee_statue_ops::E040_STACK_BOTTOM_TO_TOP
        .iter()
        .copied()
        .map(CardStackToken::Good)
        .collect()
}

/// Returns the CardDefinition for E040 蜂の彫像 (Bee Statue).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E040".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![CardEffect::CardStackLoad {
            tokens: pile_bottom_to_top(),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, pile_bottom_to_top};
    use crate::card_stack::{get_stack, CardStackToken};
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardEffect, CardKind};
    use crate::cards::{verified_band_a_cards, PostPlayDestination};
    use crate::e040_bee_statue_ops::{on_after_worker_space_e040, remaining_e040_tokens};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Space};
    use serde_json::Value;

    const CARD: &str = "E040";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E040.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E040.json"
    ));
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));

    /// The printed top-of-pile order (the first take is grain).
    const TAKE_ORDER: [Good; 5] = [
        Good::Grain,
        Good::Stone,
        Good::Grain,
        Good::Stone,
        Good::Vegetable,
    ];

    /// The same five goods bottom to top, as the card loads them.
    const PILE_ORDER: [Good; 5] = [
        Good::Vegetable,
        Good::Stone,
        Good::Grain,
        Good::Stone,
        Good::Grain,
    ];

    /// What is left bottom to top once the top grain has been taken.
    const AFTER_ONE_TAKE: [Good; 4] = [
        Good::Vegetable,
        Good::Stone,
        Good::Grain,
        Good::Stone,
    ];

    fn pile(game: &Game) -> Vec<CardStackToken> {
        get_stack(&game.public.card_stacks, 0, CARD)
            .expect("E040 pile")
            .items_bottom_to_top()
            .to_vec()
    }

    fn tokens(goods: &[Good]) -> Vec<CardStackToken> {
        goods.iter().copied().map(CardStackToken::Good).collect()
    }

    fn top_good(game: &Game) -> Option<Good> {
        let stack = get_stack(&game.public.card_stacks, 0, CARD)?;
        match stack.peek().ok()? {
            CardStackToken::Good(good) => Some(*good),
            _ => None,
        }
    }

    /// 2-player game from the registered pool with E040 in seat 0's hand:
    /// seven minor improvements and seven occupations per seat, the D022
    /// fixture shape for a per-card minor improvement.
    fn e040_game(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "E040 must join the 2-player card pool through the per-card chain"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].extend(occupations.iter().take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(7).take(7).cloned());
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("E040 game setup")
    }

    /// Play E040 with the 2 clay it costs through the Meeting Place action.
    fn play_e040(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .map(|_| ())
    }

    fn game_with_e040_played() -> Game {
        let mut game = e040_game(40);
        assert_eq!(game.public.active_player, 0);
        game.public.players[0].supply.set(Good::Clay, 2);
        play_e040(&mut game).expect("E040 costs 2 clay and has no prerequisite");
        assert_eq!(remaining_e040_tokens(&game, 0), 5);
        game
    }

    /// Spaces that resolve on `Detail::None` alone, in preference order. The
    /// filler worker only ever needs to pass the turn back to seat 0.
    const FILLERS: [Space; 5] = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
    ];

    fn filler_space(game: &Game, excluded: &[Space]) -> Space {
        let legal = game.legal_spaces();
        FILLERS
            .iter()
            .copied()
            .find(|space| legal.contains(space) && !excluded.contains(space))
            .expect("a filler space must be legal")
    }

    #[test]
    fn e040_real_stack_grain_receipts_notify_c120_and_b021() {
        let set = card_set_for_game(2, true);
        let featured = ["C120", "B021", CARD];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation {
                        1
                    } else {
                        2
                    }
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 40,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C120".into(),
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::MeetingPlace, minor("B021"));
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 4);
        work(&mut game, 0, Space::MeetingPlace, minor(CARD));
        work(&mut game, 1, Space::Forest, Detail::None);
        assert_eq!(remaining_e040_tokens(&game, 0), 5);
        let mut before = game.public.players[0].supply.clone();
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.players[0].supply.grain, before.grain + 1);
        assert_eq!(game.public.players[0].supply.clay, before.clay + 1);
        assert_eq!(game.public.players[0].supply.food, before.food + 3);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
        assert_eq!(remaining_e040_tokens(&game, 0), 4);
        assert_eq!(top_good(&game), Some(Good::Stone));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 5);
        before = game.public.players[0].supply.clone();
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.players[0].supply.stone, before.stone + 1);
        assert_eq!(game.public.players[0].supply.food, before.food + 2);
        assert_eq!(game.public.players[0].supply.grain, before.grain);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
        assert_eq!(remaining_e040_tokens(&game, 0), 3);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 6);
        before = game.public.players[0].supply.clone();
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.players[0].supply.grain, before.grain + 1);
        assert_eq!(game.public.players[0].supply.clay, before.clay + 1);
        assert_eq!(game.public.players[0].supply.food, before.food + 3);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 6);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 2);
        assert_eq!(remaining_e040_tokens(&game, 0), 2);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    #[test]
    fn e040_real_saved_stack_must_match_logged_replay() {
        let set = card_set_for_game(2, true);
        let featured = ["C120", "B021", CARD];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation {
                        1
                    } else {
                        2
                    }
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 40,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C120".into(),
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::ReedBank, Detail::None);
        work(&mut game, 0, Space::MeetingPlace, minor("B021"));
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
        work(&mut game, 1, Space::GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 4);
        work(&mut game, 0, Space::MeetingPlace, minor(CARD));
        work(&mut game, 1, Space::Forest, Detail::None);
        assert_eq!(remaining_e040_tokens(&game, 0), 5);
        let before = game.public.players[0].supply.clone();
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.players[0].supply.grain, before.grain + 1);
        assert_eq!(game.public.players[0].supply.clay, before.clay + 1);
        assert_eq!(game.public.players[0].supply.food, before.food + 3);
        assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
        assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
        assert_eq!(remaining_e040_tokens(&game, 0), 4);
        assert_eq!(top_good(&game), Some(Good::Stone));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
        let mut forged = game.clone();
        let stack = crate::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, CARD)
            .unwrap();
        assert_eq!(stack.pop().unwrap(), CardStackToken::Good(Good::Stone));
        stack.push(CardStackToken::Good(Good::Grain)).unwrap();
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E040 stack"), "{error}");
    }

    /// Ledger, spec record, executable contract and the Rust definition must
    /// describe the same card.
    #[test]
    fn e040_definition_matches_the_ledger_spec_and_contract() {
        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("E040,"))
            .expect("the ledger must carry an E040 row");
        let columns: Vec<&str> = row.split(',').collect();
        assert_eq!(columns[0], CARD);
        assert_eq!(columns[1], "E");
        assert_eq!(columns[2], "minor_improvement");
        assert_eq!(columns[3], "蜂の彫像");
        assert_eq!(columns[4], "Bee Statue");
        assert_eq!(columns[6], "clay:2");
        assert_eq!(columns[7], "none", "no alternative cost");
        assert_eq!(columns[8], "none", "no prerequisite");
        assert_eq!(columns[9], "0", "no printed points");
        assert_eq!(columns[14], "none", "not banned");
        assert_eq!(columns[15], "no", "E-deck, not a base-2016 card");
        assert_eq!(columns[16], "yes", "listed on BGA");
        assert_eq!(columns[17], "yes", "playable on BGA");
        // The printed sentence names the five piled goods in load order.
        let printed = columns[32];
        assert_eq!(printed.matches("野菜1").count(), 1);
        assert_eq!(printed.matches("石1").count(), 2);
        assert_eq!(printed.matches("小麦1").count(), 2);
        assert!(printed.contains("日雇い労働者"));
        assert!(printed.contains("下から順"));

        let spec: Value = serde_json::from_str(SPEC).expect("valid E040 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "蜂の彫像");
        assert_eq!(spec["identity"]["name_en"], "Bee Statue");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"][0]["good"], "clay");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["goods"],
            serde_json::json!(["vegetable", "stone", "grain", "stone", "grain"])
        );
        assert_eq!(spec["effects"][1]["trigger"], "after_worker_space");
        assert_eq!(spec["effects"][1]["conditions"][0]["params"]["space"], "day_laborer");
        assert_eq!(spec["effects"][1]["frequency"], "every_use");
        assert_eq!(spec["effects"][1]["optional"], false);

        let contract: Value = serde_json::from_str(CONTRACT).expect("valid E040 contract");
        assert_eq!(contract["card_id"], CARD);
        assert_eq!(contract["cases"][0]["id"], "E040-normal");
        assert_eq!(contract["cases"][0]["expected"]["stack_size"], 5);
        assert_eq!(contract["cases"][1]["id"], "E040-take");
        assert_eq!(contract["cases"][1]["action"]["use_space"], "day_laborer");
        assert_eq!(contract["cases"][1]["expected"]["gained"], "grain");
        assert_eq!(contract["cases"][1]["expected"]["stack_size"], 4);

        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.use_limit.is_none(), "no printed use limit");
        assert_eq!(
            definition.effects,
            vec![CardEffect::CardStackLoad {
                tokens: pile_bottom_to_top(),
            }]
        );
        assert_eq!(pile_bottom_to_top(), tokens(&PILE_ORDER));
        assert_eq!(crate::e040_bee_statue_ops::E040_STACK_BOTTOM_TO_TOP, PILE_ORDER);
        assert_eq!(crate::e040_bee_statue_ops::E040_CARD_ID, CARD);
    }

    /// One definition site, collected into the shared pools for 2/3/4 players.
    #[test]
    fn e040_is_collected_once_and_joins_the_game_card_set() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1, "build.rs collects E040 exactly once");
        let band: Vec<_> = verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(band.len(), 1, "the band-A per-card chain holds one E040");
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let found: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.id == CARD)
                .collect();
            assert_eq!(found.len(), 1, "one E040 in the {players}-player set");
            assert_eq!(found[0].effects, card_definition().effects);
            assert_eq!(found[0].kind, CardKind::MinorImprovement);
        }
    }

    /// E040-normal: the play pays 2 clay and loads the printed pile bottom to
    /// top. The piled goods stay on the card - outside the owner's supply and
    /// outside `total_crop` - so they never score.
    #[test]
    fn e040_play_stacks_the_printed_pile_bottom_to_top() {
        let mut game = e040_game(40);
        assert_eq!(game.public.active_player, 0);
        for good in [Good::Grain, Good::Stone, Good::Vegetable] {
            game.public.players[0].supply.set(good, 0);
        }
        game.public.players[0].supply.set(Good::Clay, 2);

        play_e040(&mut game).expect("E040 play succeeds");

        let player = &game.public.players[0];
        assert_eq!(player.supply.clay, 0, "the 2 clay cost is paid");
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        // The pile comes from the general supply, not from the owner's stock.
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.stone, 0);
        assert_eq!(player.supply.vegetable, 0);
        assert_eq!(player.total_crop(Crop::Grain), 0);
        assert_eq!(player.total_crop(Crop::Vegetable), 0);
        assert_eq!(pile(&game), tokens(&PILE_ORDER));
        assert_eq!(remaining_e040_tokens(&game, 0), 5);
        assert_eq!(top_good(&game), Some(Good::Grain));
        assert_eq!(game.public.card_stacks.iter().count(), 1);
        assert!(game.validate().is_ok(), "the loaded pile must validate");
    }

    /// E040-take on the production path: a Day Laborer use takes the top good
    /// (grain) into the owner's supply and shrinks the pile, while any other
    /// space takes nothing.
    #[test]
    fn e040_day_laborer_use_takes_the_top_good() {
        let mut game = game_with_e040_played();
        assert_ne!(game.public.active_player, 0);

        // Seat 0's second worker takes a non-Day-Laborer space: nothing moves.
        let filler = filler_space(&game, &[Space::DayLaborer, Space::MeetingPlace]);
        game.apply(Action {
            space: filler,
            detail: Detail::None,
        })
        .expect("seat 1 filler placement");
        assert_eq!(game.public.active_player, 0);
        let other = filler_space(&game, &[Space::DayLaborer]);
        assert_ne!(other, Space::DayLaborer);
        let before = pile(&game);
        game.apply(Action {
            space: other,
            detail: Detail::None,
        })
        .expect("seat 0 uses a filler space");
        assert_eq!(pile(&game), before, "{other:?} takes nothing");

        // A fresh game reaches the Day Laborer space itself.
        let mut game = game_with_e040_played();
        let grain_before = game.public.players[0].supply.grain;
        let stone_before = game.public.players[0].supply.stone;
        let filler = filler_space(&game, &[Space::DayLaborer, Space::MeetingPlace]);
        game.apply(Action {
            space: filler,
            detail: Detail::None,
        })
        .expect("seat 1 filler placement");
        assert_eq!(game.public.active_player, 0);
        assert!(game.legal_spaces().contains(&Space::DayLaborer));
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 0 uses the Day Laborer space");

        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, grain_before + 1);
        assert_eq!(player.supply.stone, stone_before, "stone is not on top");
        assert_eq!(player.supply.food, food_before + 2, "Day Laborer pays 2");
        assert_eq!(remaining_e040_tokens(&game, 0), 4);
        assert_eq!(pile(&game), tokens(&AFTER_ONE_TAKE));
        assert_eq!(top_good(&game), Some(Good::Stone));
        assert!(game.validate().is_ok());
    }

    /// The take belongs to the pile's owner: another seat's Day Laborer use
    /// moves nothing.
    #[test]
    fn e040_other_players_day_laborer_does_not_touch_the_pile() {
        let mut game = game_with_e040_played();
        assert_ne!(game.public.active_player, 0);
        let seat1_food = game.public.players[1].supply.food;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 uses the Day Laborer space");
        assert_eq!(remaining_e040_tokens(&game, 0), 5);
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[1].supply.food, seat1_food + 2);
        assert!(game.validate().is_ok());
    }

    /// The five printed takes in order, then a clean no-op. This drives the
    /// function the engine hook calls once per Day Laborer use, so the whole
    /// pile order and the exhaustion cleanup stay pinned.
    #[test]
    fn e040_five_uses_take_the_printed_order_and_prune_the_pile() {
        let mut game = game_with_e040_played();
        for (index, expected) in TAKE_ORDER.iter().copied().enumerate() {
            assert_eq!(top_good(&game), Some(expected), "take #{index}");
            let taken = on_after_worker_space_e040(&mut game, 0, Space::DayLaborer);
            assert_eq!(taken.expect("the take must resolve"), Some(expected));
            assert_eq!(remaining_e040_tokens(&game, 0), 4 - index);
            assert!(game.validate().is_ok());
        }
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 2);
        assert_eq!(player.supply.stone, 2);
        assert_eq!(player.supply.vegetable, 1);
        assert!(get_stack(&game.public.card_stacks, 0, CARD).is_none());
        assert_eq!(top_good(&game), None);
        let stacks_before = game.public.card_stacks.clone();
        let grain_before = game.public.players[0].supply.grain;
        let sixth = on_after_worker_space_e040(&mut game, 0, Space::DayLaborer);
        assert_eq!(sixth.expect("an empty pile is not an error"), None);
        assert_eq!(game.public.card_stacks, stacks_before);
        assert_eq!(game.public.players[0].supply.grain, grain_before);
        // Spaces other than the Day Laborer never take, even with a full pile.
        let mut fresh = game_with_e040_played();
        for space in [Space::Forest, Space::ClayPit, Space::Fishing] {
            let taken = on_after_worker_space_e040(&mut fresh, 0, space);
            assert_eq!(taken.expect("no-op"), None, "{space:?} must not take");
        }
        assert_eq!(remaining_e040_tokens(&fresh, 0), 5);
    }
}
