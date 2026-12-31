"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A140: Shovel Bearer grants food equal to the clay on the other accumulation space", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A140", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A140", "E2E_SETUP_A140"],
    definitions: {E2E_SETUP_A140: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A140");
  view = await playOccupation(ctx, "A140", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A140"));

  view = await driveUntil(api, view, v => v.legal.includes("clay_pit") &&
    (v.public.accumulations?.hollow ?? 0) > 0, safe);
  const hollow = view.public.accumulations.hollow;
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.food - before.food, hollow, "gains food equal to the clay held on the hollow");
  assert.ok(after.clay > before.clay, "the clay pit itself still pays out clay");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.food);
    assert.equal(loaded.public.players[0].supply.clay, after.clay);
    assert.ok(loaded.public.players[0].played_cards.includes("A140"));
  });
  assert.deepEqual(errors, []);
});
