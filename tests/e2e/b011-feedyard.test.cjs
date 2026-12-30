"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, readSavedGame, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B011: Feedyard is played for clay and grain, scores 1 point and opens a mixed animal holding scaled by pastures", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B011", {clay: 1, grain: 1});
  const ctx = await start(t, {cardIds: ["B011", "E2E_SETUP_B011"], definitions: {E2E_SETUP_B011: setup}});
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B011");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B011");
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay - 1, "1 clay cost");
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain cost");
  assert.ok(after.played_cards.includes("B011"));
  assert.equal(after.card_points, 1, "1 printed victory point");
  const saved = await readSavedGame(ctx);
  const holding = saved.public.players[0].card_animal_holdings.find(h => h.card_id === "B011");
  assert.ok(holding, "B011 registers an animal holding");
  assert.equal(holding.kind, "mixed", "different animal types may share the card");
  assert.equal(holding.capacity, "per_pasture", "capacity equals the number of pastures on the farm");
  assert.equal(holding.unused_food_yield, true, "unused capacity yields food after breeding");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B011"));
    assert.equal(loaded.public.players[0].card_points, 1);
  });
  assert.deepEqual(errors, []);
});
