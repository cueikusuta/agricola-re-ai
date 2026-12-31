"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B077: Loam Pit adds 3 clay whenever the owner uses Day Laborer", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B077", {food: 10});
  const second = setupOccupation("E2E_OCC_B077_1", {});
  const third = setupOccupation("E2E_OCC_B077_2", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B077", "E2E_SETUP_B077", "E2E_OCC_B077_1", "E2E_OCC_B077_2"],
    definitions: {E2E_SETUP_B077: setup, E2E_OCC_B077_1: second, E2E_OCC_B077_2: third},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B077");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B077_1", "lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B077_2", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 3, "three occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B077");
  assert.ok(view.public.players[0].played_cards.includes("B077"));

  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay + 3, "the extra 3 clay from Loam Pit");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B077"));
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
  });
  assert.deepEqual(errors, []);
});
