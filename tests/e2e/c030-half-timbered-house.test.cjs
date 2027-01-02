"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C030: Half-Timbered House adds 1 bonus point per stone room at end scoring", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C030",
    {food: 20, wood: 10, clay: 20, stone: 20, reed: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C030", "E2E_SETUP_C030"],
    definitions: {E2E_SETUP_C030: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C030");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C030");
  assert.ok(view.public.players[0].played_cards.includes("C030"));

  const renovate = async () => {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 600);
    view = await api("/api/play", {
      space: "house_redevelopment",
      detail: {RenovateDetailed: {
        bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
      }},
    });
  };
  await renovate();
  assert.equal(view.public.players[0].house, "clay", "renovated to a clay house");
  await renovate();
  assert.equal(view.public.players[0].house, "stone", "renovated to a stone house");
  const rooms = view.public.players[0].farm.filter(cell => cell.tile === "Room").length;
  assert.ok(rooms >= 2, "the stone house has rooms");

  let guard = 0;
  while (!view.public.finished && guard++ < 800) {
    assert.equal(view.decision, null, "no unexpected decision while finishing the game");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.finished, true, "the game reached the end");
  assert.equal(view.standings.scores[0].categories.card_bonus, rooms,
    "C030 contributes 1 bonus point per stone room");

  const scores = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scores);
  });
  assert.deepEqual(errors, []);
});
