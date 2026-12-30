"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, readSavedGame, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B012: Stockyard is played for wood and stone, scores 1 point and opens a fixed same-species animal holding", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B012", {wood: 1, stone: 1});
  const ctx = await start(t, {cardIds: ["B012", "E2E_SETUP_B012"], definitions: {E2E_SETUP_B012: setup}});
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B012");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B012");
  const after = view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.stone, before.supply.stone - 1, "1 stone cost");
  assert.ok(after.played_cards.includes("B012"));
  assert.equal(after.card_points, 1, "1 printed victory point");
  const saved = await readSavedGame(ctx);
  const holding = saved.public.players[0].card_animal_holdings.find(h => h.card_id === "B012");
  assert.ok(holding, "B012 registers an animal holding");
  assert.equal(holding.kind, "same_species", "only one animal type may live on the card");
  assert.deepEqual(holding.capacity, {fixed: 3}, "up to 3 animals, not scaled by pastures");
  assert.equal(holding.unused_food_yield, false, "the holding does not pay unused-capacity food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B012"));
    assert.equal(loaded.public.players[0].card_points, 1);
  });
  assert.deepEqual(errors, []);
});
