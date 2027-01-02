"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A136: Drudgery Reeve grants wood by remaining rounds and scores all building-resource thresholds", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A136", {food: 30, wood: 10, clay: 10, reed: 10, stone: 10});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A136", "E2E_SETUP_A136"],
    definitions: {E2E_SETUP_A136: setup},
  });
  const {errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A136");
  const beforeWood = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "A136", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A136"));
  assert.equal(view.public.players[0].supply.wood - beforeWood, 4, "9+ unstarted rounds grant 4 wood");
  assert.equal(view.standings.scores[0].categories.card_bonus, 5, "3+ of every building resource scores 5 all-player points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A136"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 5);
  });
  assert.deepEqual(errors, []);
});
