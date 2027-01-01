"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("B167: Stable Sergeant offers paying 2 food for 1 sheep, 1 boar and 1 cattle on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B167", {food: 20, wood: 12});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B167", "E2E_SETUP_B167"],
    definitions: {E2E_SETUP_B167: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B167");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1], [2]]}}});
  assert.equal(view.public.players[0].pastures.length, 2, "two pastures were built");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("B167"),
    quietPick, 400);
  view = await playOccupation(ctx, "B167");
  assert.ok(view.public.players[0].played_cards.includes("B167"));
  assert.equal(view.decision?.type, "b167_stable_master",
    `B167 must ask whether to pay 2 food for 1 sheep, 1 boar and 1 cattle (decision=${JSON.stringify(view.decision)}, pastures=${JSON.stringify(view.public.players[0].pastures)})`);
  assert.equal(view.decision.food_cost, 2);
  const foodBefore = view.public.players[0].supply.food;
  assert.equal(animalCount(view.public.players[0], "sheep"), 0, "no sheep is placed before the choice");
  assert.equal(animalCount(view.public.players[0], "boar"), 0, "no boar is placed before the choice");
  assert.equal(animalCount(view.public.players[0], "cattle"), 0, "no cattle is placed before the choice");
  view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: true});
  assert.equal(view.decision, null, "accepting the offer closes the decision");
  assert.equal(view.public.players[0].supply.food, foodBefore - 2, "B167 paid 2 food");
  assert.equal(animalCount(view.public.players[0], "sheep"), 1, "B167 granted 1 sheep");
  assert.equal(animalCount(view.public.players[0], "boar"), 1, "B167 granted 1 boar");
  assert.equal(animalCount(view.public.players[0], "cattle"), 1, "B167 granted 1 cattle");
  assert.deepEqual(errors, []);
});
