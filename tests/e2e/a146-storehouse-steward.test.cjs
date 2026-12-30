"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A146: Storehouse Steward gains 1 matching resource for exactly 2/3/4/5 food taken from a food accumulation space", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A146", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A146", "E2E_SETUP_A146"],
    definitions: {E2E_SETUP_A146: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A146");
  view = await playOccupation(ctx, "A146", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A146"));

  view = await driveUntil(api, view, v => v.legal.includes("fishing") &&
    (v.public.accumulations?.fishing ?? 0) >= 2 && (v.public.accumulations?.fishing ?? 0) <= 5, safe);
  const pile = view.public.accumulations.fishing;
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.food - before.food, pile, "fishing takes the accumulated food");
  assert.equal(after.stone - before.stone, 1, "taking exactly 2 food gains 1 stone");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.food);
    assert.equal(loaded.public.players[0].supply.stone, after.stone);
    assert.ok(loaded.public.players[0].played_cards.includes("A146"));
  });
  assert.deepEqual(errors, []);
});
