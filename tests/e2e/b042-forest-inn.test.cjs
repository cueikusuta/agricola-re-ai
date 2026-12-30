"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Scope: the owner takes the 9-wood branch of the Forest Inn space through the
// Web API. The 5-wood/7-wood branches, declining or paying short, the 1-food
// toll for a non-owner visitor, and choosing the branch in the browser form are
// not covered by this test.
test("B042: Forest Inn becomes a shared action space that trades 9 wood for 8 wood and 7 food", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B042", {clay: 6, reed: 6, wood: 16, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B042", "E2E_SETUP_B042"],
    definitions: {E2E_SETUP_B042: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B042");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && v.public.round <= 6, safe);
  const paid = view.public.players[0].supply;
  view = await playMinor(ctx, "B042");
  assert.ok(view.public.players[0].played_cards.includes("B042"));
  assert.equal(view.public.players[0].supply.clay, paid.clay - 1, "pays 1 clay");
  assert.equal(view.public.players[0].supply.reed, paid.reed - 1, "pays 1 reed");

  view = await driveUntil(api, view,
    v => v.legal.includes("forest_inn") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "forest_inn", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 9 + 8, "trades 9 wood for 8 wood");
  assert.equal(after.food, before.food + 7, "and 7 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B042"));
    assert.equal(loaded.public.players[0].supply.food, after.food);
    assert.equal(loaded.public.players[0].supply.wood, after.wood);
  });
  assert.deepEqual(errors, []);
});
