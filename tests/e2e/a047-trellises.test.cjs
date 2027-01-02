"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A047: Trellises places 1 food on each of the next N round spaces, up to the fences built", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A047", {wood: 10, food: 8});
  const ctx = await start(t, {cardIds: ["A047", "E2E_SETUP_A047"], definitions: {E2E_SETUP_A047: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A047");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.players[0].fences.length, 6, "six fence pieces are placed");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "A047");
  assert.equal(view.public.round, round + 1, "the next round begins after the play");
  const after = view.public.players[0];
  assert.equal(after.supply.food, foodBefore + 1, "the food placed on round current+1 is collected at its start");
  const deliveries = after.round_space_deliveries;
  const expectedTargets = [2, 3, 4, 5, 6].map(offset => round + offset).filter(target => target <= 14);
  assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), expectedTargets);
  for (const target of expectedTargets) {
    assert.equal(deliveries[String(target)][0].card_id, "A047");
    assert.deepEqual(deliveries[String(target)][0].payload, {good: {good: "food", amount: 1}});
  }
  view = await drive(api, view, v => v.public.round === round + 2 && !v.decision, v => idleAction(v));
  const remaining = view.public.players[0].round_space_deliveries;
  assert.equal(remaining[String(round + 2)], undefined, "the round current+2 delivery is collected");
  assert.ok(remaining[String(round + 3)], "later deliveries stay scheduled");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
    assert.ok(loaded.public.players[0].played_cards.includes("A047"));
  });
  assert.deepEqual(errors, []);
});
