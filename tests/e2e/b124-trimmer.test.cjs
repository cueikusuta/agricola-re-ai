"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCells, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("B124: Trimmer gains 2 stone after enclosing a new pasture", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B124", {food: 20, wood: 12, clay: 4, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B124", "E2E_SETUP_B124"],
    definitions: {E2E_SETUP_B124: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B124");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("lessons") && !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B124");
  assert.ok(view.public.players[0].played_cards.includes("B124"));

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("fencing") && !v.decision && !v.harvest &&
      emptyCells(v.public.players[0]).length > 0);
  const before = view.public.players[0];
  const cell = emptyCells(before)[0];
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  const after = view.public.players[0];
  assert.equal(after.pastures.length, 1, "the new pasture is enclosed");
  assert.equal(after.supply.stone, before.supply.stone + 2,
    "Trimmer grants 2 stone after fencing a new pasture");
  assert.equal(after.supply.wood, before.supply.wood - 4, "the pasture paid four fence wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B124"));
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
  });
  assert.deepEqual(errors, []);
});
