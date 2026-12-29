"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A109: Small Trader grants 3 food when playing a minor improvement via the Major Improvement action", {
  timeout: 180000,
}, async t => {
  const minor = {id: "E2E_MINOR_A109", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A109", "E2E_MINOR_A109"],
    definitions: {E2E_MINOR_A109: minor},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "A109");
  assert.ok(view.public.players[0].played_cards.includes("A109"));

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {PlayMinor: {card_id: "E2E_MINOR_A109"}},
  });
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("E2E_MINOR_A109"));
  assert.equal(after.supply.food, before + 3,
    "A109 grants 3 food when the minor is played through the Major Improvement action");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A109"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
