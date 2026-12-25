//! A035 Swimming Class: ordinary play, returning-home scoring, and replay.
//! Birthplace attribution is verified separately from the scoring rule.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space, Tile};
use agricola_re_ai::returning_home::{ReturningHomeContext, ReturningHomeStage};
use agricola_re_ai::undeployed_person_ops::{
    deploy_undeployed_person, DeployUndeployedPersonResult,
};

const OWNER: usize = 0;
const OTHER: usize = 1;
const A035: &str = "A035";
const OCCUPATIONS: [&str; 2] = ["A087", "A088"];

fn a035_game() -> Game {
    let set = card_set_for_game(2, true);
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| {
            card.kind == CardKind::Occupation && !OCCUPATIONS.contains(&card.id.as_str())
        })
        .map(|card| card.id.clone());
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != A035)
        .map(|card| card.id.clone());
    let mut owner = vec![A035.into()];
    owner.extend(OCCUPATIONS.map(str::to_owned));
    owner.extend(occupations.by_ref().take(5));
    owner.extend(minors.by_ref().take(6));
    let other = occupations.take(7).chain(minors.take(7)).collect();
    Game::with_cards_and_hands_with_start_player(Config::default(), set, vec![owner, other], OWNER)
        .expect("legal hands from the standard card set")
}

fn place(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("R{} {seat} at {space:?}: {error}", game.public.round));
}

fn play_a035() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: A035.into(),
        },
    }
}

/// placement.newborn@1 readback: the attribution sum at `(owner, space)`.
fn attributed_newborns(game: &Game, owner: usize, space: Space) -> usize {
    ReturningHomeContext::from_game(game, ReturningHomeStage::DuringReturningHome, None)
        .placement_newborns_at(owner, space)
}

fn a035_game_before_growth_round() -> Game {
    let mut game = a035_game();
    for (occupation, resource) in OCCUPATIONS
        .into_iter()
        .zip([Space::Forest, Space::ReedBank])
    {
        let before = game.save_json().expect("save before play");
        assert!(
            game.apply(play_a035()).is_err(),
            "fewer than two occupations"
        );
        assert_eq!(game.save_json().expect("save after rejected play"), before);
        place(
            &mut game,
            OWNER,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: occupation.into(),
            },
        );
        place(&mut game, OTHER, Space::ClayPit, Detail::None);
        place(&mut game, OWNER, resource, Detail::None);
        place(&mut game, OTHER, Space::GrainSeeds, Detail::None);
    }
    place(&mut game, OWNER, Space::Forest, Detail::None);
    place(&mut game, OTHER, Space::ClayPit, Detail::None);
    place(
        &mut game,
        OWNER,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );
    place(&mut game, OTHER, Space::GrainSeeds, Detail::None);
    place(&mut game, OWNER, Space::Fishing, Detail::None);
    place(&mut game, OTHER, Space::ClayPit, Detail::None);
    let food = game.public.players[OWNER].supply.food;
    assert_eq!(game.public.active_player, OWNER);
    game.apply(play_a035())
        .expect("two occupations and one food");
    assert_eq!(game.public.players[OWNER].supply.food, food - 1);
    assert!(game.public.players[OWNER]
        .played_cards
        .iter()
        .any(|id| id == A035));
    place(&mut game, OTHER, Space::GrainSeeds, Detail::None);
    while !game
        .available_spaces()
        .contains(&Space::FamilyGrowthWithRoom)
    {
        assert!(game.public.round < 7, "the round card is in stage 2");
        fill(&mut game);
    }
    assert_eq!(game.public.active_player, OWNER);
    game
}

#[test]
fn a035_same_round_fishing_and_normal_growth_score_once_and_replay() {
    let mut game = a035_game_before_growth_round();
    place(&mut game, OWNER, Space::Fishing, Detail::None);
    place(&mut game, OTHER, Space::ClayPit, Detail::None);
    place(&mut game, OWNER, Space::FamilyGrowthWithRoom, Detail::None);
    assert_eq!(attributed_newborns(&game, OWNER, Space::Fishing), 0);
    assert_eq!(
        attributed_newborns(&game, OWNER, Space::FamilyGrowthWithRoom),
        1
    );
    assert_eq!(game.public.players[OWNER].bonus_points, 0);

    let mut loaded = Game::load_json(&game.save_json().expect("save before returning"))
        .expect("reload before returning");
    let mut wrong_newborn = game.clone();
    wrong_newborn
        .public
        .returning_home
        .placements
        .iter_mut()
        .find(|record| record.owner == OWNER && record.is_newborn)
        .expect("the normal growth newborn is recorded")
        .is_newborn = false;
    assert!(Game::load_json(&wrong_newborn.save_json().expect("save edited ledger")).is_err());

    for current in [&mut game, &mut loaded] {
        place(current, OTHER, Space::GrainSeeds, Detail::None);
        assert_eq!(current.public.players[OWNER].bonus_points, 2);
        assert_eq!(current.public.players[OTHER].bonus_points, 0);
    }
    let saved = game.save_json().expect("save after points");
    assert_eq!(loaded.save_json().expect("resave replayed branch"), saved);
    let mut game = Game::load_json(&saved).expect("reload the scored game");
    assert_eq!(game.public.players[OWNER].bonus_points, 2);
    let following_round = game.public.round;
    place(&mut game, OWNER, Space::Fishing, Detail::None);
    while game.public.round == following_round {
        fill(&mut game);
    }
    assert_eq!(game.public.players[OWNER].bonus_points, 2);
}

#[test]
fn a035_another_seats_fishing_does_not_trigger_own_newborn_bonus() {
    let mut game = a035_game_before_growth_round();
    place(&mut game, OWNER, Space::DayLaborer, Detail::None);
    place(&mut game, OTHER, Space::Fishing, Detail::None);
    place(&mut game, OWNER, Space::FamilyGrowthWithRoom, Detail::None);
    assert_eq!(game.public.players[OWNER].newborns, 1);
    place(&mut game, OTHER, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.players[OWNER].bonus_points, 0);
    assert_eq!(game.public.players[OTHER].bonus_points, 0);
}

#[test]
fn a035_placement_newborn_attribution_follows_the_apply_commit_path() {
    let mut game = Game::with_cards(Config::default(), card_set_for_game(2, true)).expect("game");
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    // The Family Growth action's placement created 1 newborn (新生児); the
    // commit path must attribute it to that placement through the funnel.
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .expect("family growth placement");
    assert_eq!(game.public.players[0].newborns, 1);
    assert_eq!(
        attributed_newborns(&game, 0, Space::FamilyGrowthWithRoom),
        1,
        "the newborn is attributed to the placement whose action created it"
    );
    let adult = game
        .public
        .returning_home
        .placements
        .iter()
        .find(|rec| rec.owner == 0 && !rec.is_newborn && rec.space == Space::FamilyGrowthWithRoom)
        .expect("adult placement record");
    assert_eq!(adult.newborns_created, 1);
    let newborn_records = game
        .public
        .returning_home
        .placements
        .iter()
        .filter(|rec| rec.owner == 0 && rec.is_newborn)
        .filter(|rec| rec.space == Space::FamilyGrowthWithRoom)
        .count();
    assert_eq!(
        newborn_records, 1,
        "the newborn also returns home as its own person record"
    );
}

#[test]
fn a035_placement_newborn_attribution_follows_the_undeployed_person_path() {
    let mut game = Game::with_cards(Config::default(), card_set_for_game(2, true)).expect("game");
    game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    game.public.round = 1;
    game.public.players[0].farm[1].tile = Tile::Room;
    // The card-granted immediate deployment (D103's mechanism) commits its
    // placement through `record_work_phase_commit` like `Game::apply`; its
    // newborn delta must land in the same funnel.
    let result = deploy_undeployed_person(&mut game, 0, Space::FamilyGrowthWithRoom, Detail::None)
        .expect("deploy");
    assert_eq!(
        result,
        DeployUndeployedPersonResult::Deployed {
            space: Space::FamilyGrowthWithRoom
        }
    );
    assert_eq!(game.public.players[0].newborns, 1);
    assert_eq!(
        attributed_newborns(&game, 0, Space::FamilyGrowthWithRoom),
        1,
        "the undeployed-person commit path attributes its newborn like the apply path"
    );
}

#[test]
fn a035_placement_commit_paths_all_record_through_the_funnel() {
    // placement.newborn@1's update path is exactly one funnel:
    // `ReturningHomeRoundLedger::attribute_newborns_to_placement`, reached from
    // `Game::record_work_phase_commit` (the commit path shared by every
    // worker-placement commit site) and the late-birth resume path. This guard
    // proves no placement-finalization path skips the funnel: every production
    // `commit_worker_placement` call must couple with `record_work_phase_commit`
    // (which owns the attribution), and no commit-path file may record newborns
    // directly again.
    //
    // Documented non-signals: `src/validation.rs` reproduces bookkeeping on a
    // private Flail expected-state without the public ledger;
    // `src/worker_relocation.rs`'s production `place_worker_on_card` (D103) is
    // a card-home placement with no work action and no newborn delta (it
    // bypasses `commit_worker_placement` entirely and returns via
    // `return_card_hosted_workers`), and its `commit_worker_placement` callers
    // are `#[cfg(test)]`-only.
    let sources = [
        ("src/engine.rs", include_str!("../src/engine.rs")),
        (
            "src/model/pending_resume.rs",
            include_str!("../src/model/pending_resume.rs"),
        ),
        (
            "src/model/pending_resume/post_work.rs",
            include_str!("../src/model/pending_resume/post_work.rs"),
        ),
        (
            "src/model/pending_resume/room_event.rs",
            include_str!("../src/model/pending_resume/room_event.rs"),
        ),
        (
            "src/undeployed_person_ops.rs",
            include_str!("../src/undeployed_person_ops.rs"),
        ),
        ("src/validation.rs", include_str!("../src/validation.rs")),
    ];
    for (path, text) in sources {
        // Production code only: everything above the first test module.
        let production = match text.find("\n#[cfg(test)]") {
            Some(idx) => &text[..idx],
            None => text,
        };
        for (offset, _) in production.match_indices("commit_worker_placement(") {
            let line_start = production[..offset].rfind('\n').map_or(0, |i| i + 1);
            let line_end = production[offset..]
                .find('\n')
                .map_or(production.len(), |i| offset + i);
            let line = production[line_start..line_end].trim_start();
            if line.starts_with("fn ")
                || line.starts_with("pub fn ")
                || line.starts_with("pub(crate) fn ")
            {
                continue; // the funnel-pairing contract is on call sites
            }
            let window = &production[offset..production.len().min(offset + 800)];
            let paired = window.contains("record_work_phase_commit(");
            assert!(
                paired || path == "src/validation.rs",
                "{path}: commit_worker_placement at byte {offset} is not followed by \
                 record_work_phase_commit — every placement-finalization path must record \
                 the placement.newborn@1 attribution through the single funnel"
            );
        }
        if path != "src/returning_home.rs" {
            assert!(
                !production.contains("record_newborn_placement("),
                "{path}: records newborns outside attribute_newborns_to_placement; \
                 placement.newborn@1 updates must funnel through one place"
            );
        }
    }
}

/// A fully logged family-growth scene (no out-of-band state, so it can be
/// saved and replayed): fill placements until the Family Growth (no room)
/// round space card arrives, and take it — creating 1 real newborn (新生児)
/// that `record_work_phase_commit` attributes to that growth placement
/// through the placement.newborn@1 funnel. Returns the game and the seat
/// that grew.
fn game_with_real_growth() -> (Game, usize) {
    let mut game = Game::with_cards(Config::default(), card_set_for_game(2, true)).expect("game");
    while !game.available_spaces().contains(&Space::FamilyGrowthNoRoom) {
        assert!(
            game.public.round <= 14,
            "round spaces must arrive within the game"
        );
        fill(&mut game);
    }
    let grower = game.public.active_player;
    game.apply(Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    })
    .expect("family growth placement");
    (game, grower)
}

/// One deterministic filler placement (the b164 recipe): the first legal
/// space from a safe list, `Detail::None`.
fn fill(game: &mut Game) {
    use Space::*;
    let legal = game.legal_spaces();
    let space = [
        Fishing,
        DayLaborer,
        Grove,
        Copse,
        Forest,
        ClayPit,
        ReedBank,
        GrainSeeds,
        Hollow,
        TravelingPlayers,
        EasternQuarry,
        WesternQuarry,
        VegetableSeeds,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .expect("a filler space must be legal");
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|error| panic!("filler placement at {space:?}: {error}"));
}

#[test]
fn a035_placement_newborn_attribution_restores_from_old_save() {
    let (game, grower) = game_with_real_growth();
    assert_eq!(game.public.players[grower].newborns, 1);
    assert_eq!(
        attributed_newborns(&game, grower, Space::FamilyGrowthNoRoom),
        1
    );
    let saved = game.save_json().expect("save");
    // The honest save round-trips: its attribution matches the logged replay
    // and its integrity stamp binds the attribution.
    assert_eq!(
        Game::load_json(&saved)
            .expect("load")
            .save_json()
            .expect("resave"),
        saved
    );

    // A pre-attribution save: the same placement records without
    // `newborns_created` (the serde default keeps them zero) and no integrity
    // stamp (pre-Step3 saves stamp `integrity_hash: null`, whose check is
    // skipped). Loading must re-derive the attribution from the logged replay.
    let mut value: serde_json::Value = serde_json::from_str(&saved).expect("parse save");
    for record in value["public"]["returning_home"]["placements"]
        .as_array_mut()
        .expect("placement records")
    {
        record
            .as_object_mut()
            .expect("record object")
            .remove("newborns_created");
    }
    value["log"]["integrity_hash"] = serde_json::Value::Null;
    let old_save = value.to_string();

    let restored = Game::load_json(&old_save).expect("old save must load");
    assert_eq!(
        attributed_newborns(&restored, grower, Space::FamilyGrowthNoRoom),
        1,
        "旧セーブ復元: the attribution is re-derived from the logged action replay"
    );
    assert_eq!(restored.public.players[grower].newborns, 1);
    // The restored state saves and reloads consistently.
    let resaved = restored.save_json().expect("resave");
    assert_eq!(
        Game::load_json(&resaved)
            .expect("reload")
            .save_json()
            .expect("resave twice"),
        resaved
    );
}

#[test]
fn a035_placement_newborn_attribution_rejects_forged_saves() {
    let (game, _grower) = game_with_real_growth();
    let saved = game.save_json().expect("save");

    // Fabricating 2 attributed newborns must not load: the attribution is
    // cross-checked against the logged action replay (and bound into the
    // integrity stamp, which catches the edit even before the replay check).
    let forged = saved
        .replace("\"newborns_created\":1", "\"newborns_created\":2")
        .replace("\"newborns_created\": 1", "\"newborns_created\": 2");
    assert_ne!(forged, saved, "the forgery must change the save");
    let error = Game::load_json(&forged).expect_err("forged attribution must not load");
    assert!(
        error.contains("placement newborn attribution differs"),
        "unexpected error: {error}"
    );

    // Even without the stamp (a legacy-style save), the replay cross-check
    // alone rejects the fabrication.
    let mut value: serde_json::Value = serde_json::from_str(&forged).expect("parse forged save");
    value["log"]["integrity_hash"] = serde_json::Value::Null;
    let error = Game::load_json(&value.to_string()).expect_err("unstamped forgery must not load");
    assert!(
        error.contains("placement newborn attribution differs"),
        "unexpected error: {error}"
    );
}
