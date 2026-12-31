//! A035 水泳教室 (Swimming Class) and its placement.newborn@1 contract.
//!
//! Issue #2211: 「各ラウンドの帰宅フェイズに累積スペース「漁」の人物を戻したら、
//! 同時に戻した新生児1人につきボーナス2点を得る。」 The card grants 2 bonus
//! points per newborn (新生児) that the owner's placements at the accumulation
//! space 「漁」 (Fishing) created this round — the newborns that returned home
//! together with those placements.
//!
//! The counting state is the per-placement newborn attribution
//! (`placement.newborn@1`): `WorkerPlacementRecord::newborns_created`, derived
//! from placement events and funneled through
//! `ReturningHomeRoundLedger::attribute_newborns_to_placement` from every
//! placement-finalization path. These tests cover the BGA contract cases
//! (`A035-normal` two newborns on 漁 → 4 bonus points, `A035-not-triggered`),
//! inherit the closed PR #1156 scene (two newborns on the first Fishing
//! placement, +4 at the returning-home phase, no further points next round),
//! and prove the attribution contract: no placement-commit path can leak it,
//! old saves without it are re-derived from the logged replay, and forged
//! saves are rejected.
//!
//! Every test name starts with `a035` so `cargo nextest run a035` runs the
//! whole issue's verification.

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, RoundCard, Space, Tile};
use agricola_re_ai::returning_home::{ReturningHomeContext, ReturningHomeStage};
use agricola_re_ai::undeployed_person_ops::{
    deploy_undeployed_person, DeployUndeployedPersonResult,
};

/// A two-player card game where `owner` (the start player) is dealt A035 and
/// has played it (the contract cases run `effect_only`: the effect machinery,
/// not the play flow).
fn game_with_a035() -> (Game, usize) {
    let mut game =
        Game::with_cards(Config::default(), card_set_for_game(2, true)).expect("card game");
    assert!(
        game.card_set.definition("A035").is_some(),
        "A035 must be dealt at every supported player count"
    );
    let owner = game.public.active_player;
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A035");
    }
    game.cards.undealt.retain(|id| id != "A035");
    game.public.players[owner].played_cards.push("A035".into());
    (game, owner)
}

/// Complete one full round with `owner` first on 漁 (Fishing): the exact
/// PR #1156 scene — four placements, one round.
fn play_fishing_round(game: &mut Game) {
    for space in [
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("placement at {space:?}: {error}"));
    }
}

/// placement.newborn@1 readback: the attribution sum at `(owner, space)`.
fn attributed_newborns(game: &Game, owner: usize, space: Space) -> usize {
    ReturningHomeContext::from_game(game, ReturningHomeStage::DuringReturningHome, None)
        .placement_newborns_at(owner, space)
}

#[test]
fn a035_normal_two_newborns_on_fishing_grant_four_bonus_points() {
    let (mut game, owner) = game_with_a035();
    // The exact PR #1156 scene: owner first on 漁 (Fishing)…
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("owner places on 漁");
    assert_eq!(
        game.public.round, 1,
        "the round is still running before the injection"
    );
    // …its placement action created 2 newborns (新生児) — the
    // placement.newborn@1 attribution — and three more placements finish
    // the round, returning everyone home at the end.
    game.public
        .returning_home
        .attribute_newborns_to_placement(owner, Space::Fishing, 2);
    for space in [Space::Forest, Space::ClayPit, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("placement at {space:?}: {error}"));
    }
    assert_eq!(
        game.public.round, 2,
        "the round completed and workers returned"
    );
    assert_eq!(
        game.public.players[owner].bonus_points, 4,
        "A035-normal: two newborns returned from 漁 grant 2 × 2 = 4 bonus points"
    );
    let other = (owner + 1) % game.public.players.len();
    assert_eq!(game.public.players[other].bonus_points, 0);

    // PR #1156 scene, second half: round 2 without newborns grants nothing.
    play_fishing_round(&mut game);
    assert_eq!(game.public.round, 3);
    assert_eq!(
        game.public.players[owner].bonus_points, 4,
        "A035-not-triggered: no newborns on 漁, no further points"
    );
    // The scene's newborns are injected out of band exactly like the BGA
    // contract case setup (`newborns_on_fishing: 2`), so this state is not a
    // replay-reproducible save; save integrity and old-save restoration are
    // proven with real logged births in
    // `a035_placement_newborn_attribution_restores_from_old_save` and
    // `a035_placement_newborn_attribution_rejects_forged_saves`.
}

#[test]
fn a035_not_triggered_without_newborns_on_fishing() {
    let (mut game, owner) = game_with_a035();
    play_fishing_round(&mut game);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[owner].bonus_points, 0,
        "A035-not-triggered: a round without newborns on 漁 grants nothing"
    );
    assert_eq!(attributed_newborns(&game, owner, Space::Fishing), 0);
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
            "src/model/pending_resume/worker_placement.rs",
            include_str!("../src/model/pending_resume/worker_placement.rs"),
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
