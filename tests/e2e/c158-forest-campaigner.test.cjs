"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup, woodOnAccumulations} = require("./support/verify-batch19.cjs");

test("C158: Forest Campaigner grants 1 food before a placement when 8 wood lie on accumulation spaces", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_C158");
  const ctx = await start(t, {players: 4, cardIds: ["C158", "E2E_SETUP_C158"], definitions: {E2E_SETUP_C158: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_C158") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_C158");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C158") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "C158");
  assert.ok(view.public.players[0].played_cards.includes("C158"));
  view = await driveUntil(api, view,
    v => woodOnAccumulations(v) >= 8 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 600);
  assert.ok(woodOnAccumulations(view) >= 8, "eight wood lie on accumulation spaces");
  const space = ["farmland", "clay_pit", "reed_bank", "forest", "copse", "grove", "hollow", "grain_seeds"]
    .find(id => view.legal.includes(id));
  assert.ok(space, "a food-free action space is available");
  const detail = space === "farmland"
    ? {Plow: {cell: view.detail_hints.farmland.plow_cells[0]}}
    : "None";
  const before = view.public.players[0];
  view = await api("/api/play", {space, detail});
  assert.equal(view.public.players[0].supply.food - before.supply.food, 1,
    "C158 grants 1 food before the placement");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
