"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, playOccupation, quietPick, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

// Known gap: scoring.rs counts ScoreBonusRule::CattleOnFarmSpaceWithCattle as
// farm cells whose stable_animal == Some(Cattle). Cattle kept in a fenced
// pasture (pasture.animal / pasture.quantity) score no C134 bonus, so the
// printed "1 point per farm space holding at least 1 cattle" is only granted
// for stabled cattle.
test("C134: Prince of the Ox scores 1 bonus point per farm space holding at least 1 cattle", {
  timeout: 300000,
  todo: "C134 ignores cattle kept in fenced pastures; only stabled cattle score",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C134", {food: 30, wood: 12, reed: 2, clay: 4, stone: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C134", "E2E_SETUP_C134"],
    definitions: {E2E_SETUP_C134: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C134");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C134"),
    quietPick, 600);
  view = await playOccupation(ctx, "C134");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 600);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("cattle_market") && v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.cattle_market ?? 0) > 0,
    quietPick, 900);
  const pastureId = view.public.players[0].pastures[0].id;
  view = await api("/api/play", {space: "cattle_market", detail: {Animals: {
    animal: "cattle", to_pastures: [[pastureId, 1]], to_stables: [], pet: false, cook: 0, discard: 0,
  }}});
  assert.equal(animalCount(view.public.players[0], "cattle"), 1, "1 cattle is kept in the pasture");
  for (let step = 0; step < 1500 && !view.public.finished; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no decision interrupts the remaining rounds");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true);
  assert.equal(view.standings.scores[0].categories.card_bonus, 1,
    "the pasture holding 1 cattle scores 1 bonus point");
  assert.deepEqual(errors, []);
});
