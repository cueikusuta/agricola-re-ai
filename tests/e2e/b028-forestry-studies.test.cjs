"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B028: Forestry Studies offers returning 2 wood to Forest for a free occupation hand card", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B028", {food: 2});
  const hand = {id: "E2E_HAND_B028", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["B028", "E2E_SETUP_B028", "E2E_HAND_B028"],
    definitions: {E2E_SETUP_B028: setup, E2E_HAND_B028: hand},
  });
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B028");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "B028");
  assert.equal(view.public.players[0].supply.food, foodBefore - 2, "2 food printed cost");
  assert.ok(view.public.players[0].played_cards.includes("B028"));
  assert.equal(view.hand.includes("E2E_HAND_B028"), true, "a legal occupation remains in hand");

  await ctx.reload();
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  assert.equal(cut.view.decision?.type, "after_worker_occupation", "the free occupation offer is presented");
  assert.equal(cut.view.decision?.source_card, "B028");
  const options = cut.view.decision?.options ?? [];
  assert.ok(options.some(option => option.card_id === "E2E_HAND_B028"), "the hand occupation is offered");
  const before = cut.view.public.players[0];
  assert.equal(before.supply.wood, 3, "the forest pile adds 3 wood");
  assert.equal(before.supply.food, 2, "the 2 food printed cost was paid");

  await ctx.reload();
  const choice = page.locator("#actions button", {hasText: "E2E_HAND_B028"});
  await choice.waitFor({state: "visible"});
  const accepted = await ctx.uiPost("/api/decision", () => choice.click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.ok(after.played_cards.includes("E2E_HAND_B028"), "the chosen occupation is played for free");
  assert.equal(after.supply.wood, 1, "2 of the gained wood are returned to Forest");
  assert.equal(accepted.view.public.accumulations.forest, 2, "the returned 2 wood sits on the Forest pile");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E2E_HAND_B028"));
    assert.equal(loaded.public.players[0].supply.wood, 1);
    assert.equal(loaded.public.accumulations.forest, 2);
  });
  assert.deepEqual(errors, []);
});
