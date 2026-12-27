// C032 張出便所 (Abort Oriel) - per-card definition (Issue #3453).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C032 張出便所 (Abort Oriel).
///
/// Minor improvement, cost 2 clay, 3 printed points, no effect of its own
/// (the ledger `card_text` prints only a play restriction, and the spec
/// `data/bga-card-specs/C032.json` records `effects: []`).
///
/// The printed restriction — 「いずれかのプレイヤー（あなたを含む）が自分の前
/// に出しているカードが5枚以上のとき、このカードを出すことができない。」 — is a
/// whole-table play window, so the definition carries
/// `CardRequirement::MaxCardsInPlayAnyPlayer(4)`: legal only while every seat,
/// the owner included, keeps at most 4 cards in front (5 or more closes the
/// window). "Cards in front" is the established `cards_in_front` count
/// (occupations + purchased major improvements + played minor improvements),
/// the same rule `MinimumCardsInFront` uses for E041 泥水 / D047 教会墓地, and
/// the spec's `params.max_cards: 4` is the same boundary.
///
/// Wiring: build.rs auto-collects this file into `all_per_card_definitions()`,
/// which `verified_band_c_cards()` chains, so C032 reaches the default
/// registry for 2-4 players (the spec marks it eligible at every count)
/// without a manual registration edit. The judgement lives in the shared play
/// validator (`cards::play_cost::prerequisites_met_in_context`), whose context
/// carries the public table for the engine play paths, the playability hints,
/// and the card policy. Boardless contexts (the standalone card helpers and
/// the card-granted play offers) cannot see the other seats and report the
/// window closed instead of assuming a table, so C032 is not offered there
/// (see the requirement variant's documentation).
///
/// Authority: the ledger row C032 (`card_text`, `cost` 2 clay,
/// `printed_points` 3); the third-party card database
/// agricola.cloudfree.jp/?p=3057 (checked 2026-12-25, page updated 2024-10-10,
/// unofficial) prints the same restriction; the English text recorded on the
/// unofficial playagricola.com card page (id 9375, 2019-01-10) reads "you can
/// no longer play this card when any player (including you) has 5 or more
/// cards in front of them". All three agree on the same plain play window, so
/// no unofficial ruling was needed to settle a timing or a count.
///
/// Spec: data/bga-card-specs/C032.json, test contract:
/// data/bga-card-tests/C032.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C032".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 3,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MaxCardsInPlayAnyPlayer(4),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play_in_context, cards_in_front, max_cards_in_front_any_player,
        verified_basic_card_set,
        CardDefinition, CardEffect, CardKind, CardPlayContext, CardRequirement, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Player, Space};

    const CARD: &str = "C032";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C032.json"
    ));

    fn card_with_kind(id: &str, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    // ---------------- definition / spec ----------------

    #[test]
    fn c032_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        // Ledger cost column 2 clay, printed points 3, no travel arrow.
        assert_eq!(definition.cost, vec![(Good::Clay, 2)]);
        assert_eq!(definition.points, 3);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // Ledger card_text 「5枚以上のとき出せない」 -> at most 4 in front.
        let expected = vec![CardEffect::Prerequisite {
            rule: CardRequirement::MaxCardsInPlayAnyPlayer(4),
        }];
        assert_eq!(definition.effects, expected);
    }

    #[test]
    fn c032_spec_describes_the_same_window() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C032 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "張出便所");
        assert_eq!(spec["identity"]["name_en"], "Abort Oriel");
        let cost = serde_json::json!([{ "good": "clay", "amount": 2 }]);
        assert_eq!(spec["play"]["cost"], cost);
        assert_eq!(spec["play"]["printed_points"], 3);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"], serde_json::json!([]));
        let prerequisite = &spec["play"]["prerequisites"][0];
        assert_eq!(prerequisite["predicate"], "max_cards_in_play_any_player");
        assert_eq!(prerequisite["params"]["max_cards"], 4);
    }

    // ---------------- counting rule ----------------

    #[test]
    fn c032_counts_occupations_majors_and_minors_in_front() {
        let definitions = [
            card_definition(),
            card_with_kind("OCC1", CardKind::Occupation),
            card_with_kind("OCC2", CardKind::Occupation),
            card_with_kind("MIN1", CardKind::MinorImprovement),
        ];
        let mut owner = Player::new(0, 0);
        owner.played_cards = vec!["OCC1".to_owned(), "OCC2".to_owned()];
        owner.played_cards.push("MIN1".to_owned());
        owner.improvements.push(Improvement::Fireplace2);
        // Two occupations + one minor card + one purchased major = 4.
        assert_eq!(cards_in_front(&definitions, &owner), 4);

        let mut other = Player::new(1, 0);
        other.played_cards = vec!["OCC1".to_owned()];
        assert_eq!(cards_in_front(&definitions, &other), 1);
        let table = [owner.clone(), other.clone()];
        assert_eq!(max_cards_in_front_any_player(&definitions, &table), 4);
        let reversed = [other, owner];
        assert_eq!(max_cards_in_front_any_player(&definitions, &reversed), 4);
    }

    #[test]
    fn c032_window_is_closed_at_five_cards_anywhere_on_the_table() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = card_definition();
        let mut payer = Player::new(0, 0);
        payer.supply.set(Good::Clay, 2);

        for table in 0..=4 {
            let context = CardPlayContext::with_worker_spaces(1, None);
            let context = context.with_max_cards_in_front(Some(table));
            let playable = can_play_in_context(&set, &card, &payer, context, 0);
            assert!(playable, "{table} cards in front must allow the play");
        }
        for table in [5, 6, 9] {
            let context = CardPlayContext::with_worker_spaces(1, None);
            let context = context.with_max_cards_in_front(Some(table));
            let playable = can_play_in_context(&set, &card, &payer, context, 0);
            assert!(!playable, "{table} cards in front must block the play");
        }
        // A context that cannot see the other seats fails closed.
        let boardless = CardPlayContext::with_worker_spaces(1, None);
        let playable = can_play_in_context(&set, &card, &payer, boardless, 0);
        assert!(!playable, "the boardless context must not assume a table");
    }

    // ---------------- engine ----------------

    /// Zero-point occupation fillers: the played areas of the engine fixtures
    /// are filled with these instead of real deck cards so that the boundary
    /// is a property of the test, not of the seed's deal.
    const OCCUPATION_FILLERS: [&str; 4] = ["C032O1", "C032O2", "C032O3", "C032O4"];
    /// Zero-point minor-improvement fillers (played minor cards also count as
    /// cards in front).
    const MINOR_FILLERS: [&str; 4] = ["C032M1", "C032M2", "C032M3", "C032M4"];

    /// Two-player game with C032 in seat 0's hand and the clay to pay it.
    /// C032 leaves the dealt piles first so the fixture, not the deal, pins
    /// where the card sits. The fillers stay wherever the deal put them until
    /// `place_in_front` moves them, so every definition keeps exactly one zone.
    fn game_with_c032() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        for id in OCCUPATION_FILLERS {
            set.definitions.push(card_with_kind(id, CardKind::Occupation));
        }
        for id in MINOR_FILLERS {
            set.definitions.push(card_with_kind(id, CardKind::MinorImprovement));
        }
        let config = Config {
            players: 2,
            seed: 32,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.cards.hands[0].push(CARD.to_owned());
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.active_player = 0;
        game
    }

    /// Moves `occupations` + `minors` zero-point fillers into `seat`'s played
    /// area. Each filler leaves every hand and the undealt pile first, so the
    /// one-zone-per-card invariant holds, and the fillers print no points, so
    /// `card_points` stays consistent too.
    fn place_in_front(game: &mut Game, seat: usize, occupations: usize, minors: usize) {
        let fillers = OCCUPATION_FILLERS
            .iter()
            .copied()
            .take(occupations)
            .chain(MINOR_FILLERS.iter().copied().take(minors));
        for id in fillers {
            for hand in game.cards.hands.iter_mut() {
                hand.retain(|held| held != id);
            }
            game.cards.undealt.retain(|held| held != id);
            game.public.players[seat].played_cards.push(id.to_owned());
        }
        let in_front = cards_in_front(&game.card_set.definitions, &game.public.players[seat]);
        assert_eq!(
            in_front,
            (occupations + minors) as u32,
            "seat {seat} must hold exactly the fillers in front"
        );
    }

    fn table_cards_in_front(game: &Game) -> u32 {
        max_cards_in_front_any_player(&game.card_set.definitions, &game.public.players)
    }

    fn play_c032() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    #[test]
    fn c032_engine_plays_while_every_seat_stays_at_or_below_four_in_front() {
        let mut game = game_with_c032();
        // Seat 1 sits on the boundary: 2 occupations + 2 minors = 4.
        place_in_front(&mut game, 1, 2, 2);
        assert_eq!(table_cards_in_front(&game), 4);

        game.apply(play_c032()).expect("four cards allow the play");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert_eq!(owner.supply.get(Good::Clay), 0);
        assert_eq!(owner.card_points, 3);
        // Seat 1 still holds the table maximum; the played C032 is one more
        // card in front of its own owner, not of the other seat.
        assert_eq!(table_cards_in_front(&game), 4);
    }

    #[test]
    fn c032_engine_rejects_another_player_on_five_cards_in_front() {
        let mut game = game_with_c032();
        // Seat 1 reaches 5 in front: 3 occupations + 2 minors.
        place_in_front(&mut game, 1, 3, 2);
        assert_eq!(table_cards_in_front(&game), 5);
        let before_public = game.public.clone();
        let before_cards = game.cards.clone();

        let blocked = game.apply(play_c032());
        assert!(
            blocked.is_err(),
            "another player's fifth card in front must block the play"
        );

        assert_eq!(game.public, before_public, "a blocked play changes nothing");
        assert_eq!(game.cards, before_cards, "the card stays in hand");
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);

        // One filler fewer is the fourth card: the same position plays.
        let mut legal = game.clone();
        let seat_one_front = &mut legal.public.players[1].played_cards;
        let returned = seat_one_front.pop().expect("a filler in front of seat 1");
        legal.cards.hands[1].push(returned);
        assert_eq!(table_cards_in_front(&legal), 4);
        legal.apply(play_c032()).expect("four cards allow the play");
        let owner = &legal.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
    }

    #[test]
    fn c032_engine_counts_the_owner_too() {
        let mut game = game_with_c032();
        // 「あなたを含む」: the owner's own five cards in front close the
        // window as well.
        place_in_front(&mut game, 0, 3, 2);
        assert_eq!(table_cards_in_front(&game), 5);
        let before_public = game.public.clone();

        let blocked = game.apply(play_c032());
        assert!(
            blocked.is_err(),
            "the owner's own fifth card in front must block the play"
        );

        assert_eq!(game.public, before_public);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);
    }
}
