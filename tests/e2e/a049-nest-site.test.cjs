"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A049: Nest Site gains 1 food when the non-empty Reed Bank gains a reed at round start", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A049", {food: 4});
  const ctx = await start(t, {cardIds: ["A049", "E2E_SETUP_A049"], definitions: {E2E_SETUP_A049: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A049");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "A049");
  assert.equal(view.public.round, round + 1, "the next round starts after the play");
  assert.ok((view.public.accumulations?.reed_bank ?? 0) >= 1, "the Reed Bank holds at least one reed");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("A049"));
  assert.equal(after.supply.food, foodBefore - 1 + 1,
    "A049 costs 1 food and refunds 1 food at the next round start");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.food, after.supply.food);
    assert.ok(restored.played_cards.includes("A049"));
  });
  assert.deepEqual(errors, []);
});
