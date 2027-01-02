"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D153 裕福な男 (Wealthy Man): at the start of the 1st..6th harvest, gain 1
// bonus point when grain fields >= the harvest index (1..6).
test("D153: one grain field awards 1 bonus point at the first harvest", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D153", {wood: 25});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D153", "E2E_SETUP_D153"],
    definitions: {E2E_SETUP_D153: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D153"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D153");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && (v.detail_hints?.farmland?.plow_cells ?? []).length > 0,
    idle, 800);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D153") && !v.decision && !v.harvest,
    idle, 800);
  view = await playOccupation(ctx, "D153");
  assert.ok(owner(view).played_cards.includes("D153"));
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain"}], baking: []}},
  });
  for (let step = 0; step < 300 && !view.harvest && !view.public.finished; step++) {
    assert.equal(view.decision, null);
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the first harvest starts");
  const before = owner(view).bonus_points ?? 0;
  view = await finishHarvest(api, view);
  assert.equal((owner(view).bonus_points ?? 0) - before, 1,
    "one grain field meets the first-harvest threshold and grants 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D153"));
    assert.equal(loaded.public.players[0].bonus_points, owner(view).bonus_points);
  });
  assert.deepEqual(errors, []);
});
