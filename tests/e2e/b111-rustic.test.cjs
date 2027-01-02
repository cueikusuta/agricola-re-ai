"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B111: Rustic gives 2 food and 1 bonus point for each new clay room", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B111", {clay: 12, reed: 8, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B111", "E2E_SETUP_B111"],
    definitions: {E2E_SETUP_B111: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B111");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B111");
  assert.ok(view.public.players[0].played_cards.includes("B111"));

  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {RenovateDetailed: {
      bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
    }},
  });
  assert.equal(view.public.players[0].house, "clay", "renovated to a clay house");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, safe);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  const before = view.public.players[0];
  const bonusBefore = view.standings.scores[0].categories.bonus_points;
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 2,
    "Rustic adds 2 food for the new clay room");
  assert.equal(view.standings.scores[0].categories.bonus_points, bonusBefore + 1,
    "Rustic adds 1 bonus point");
  assert.equal(after.farm.filter(cell => cell.tile === "Room").length, 3, "a third clay room stands");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B111"));
  });
  assert.deepEqual(errors, []);
});
