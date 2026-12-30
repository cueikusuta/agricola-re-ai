"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A069: Large Greenhouse places 1 vegetable on the round spaces current+4, +7 and +9", {
  timeout: 180000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP_A069_1", {wood: 4});
  const setup2 = setupOccupation("E2E_SETUP_A069_2", {food: 12});
  const ctx = await start(t, {
    cardIds: ["A069", "E2E_SETUP_A069_1", "E2E_SETUP_A069_2"],
    definitions: {E2E_SETUP_A069_1: setup1, E2E_SETUP_A069_2: setup2},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A069_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A069_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const round = view.public.round;
  const woodBefore = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "A069");
  const after = view.public.players[0];
  assert.equal(after.supply.wood, woodBefore - 2, "A069 costs 2 wood");
  const deliveries = after.round_space_deliveries;
  for (const target of [round + 4, round + 7, round + 9]) {
    assert.ok(deliveries[String(target)], `delivery at round ${target}`);
    assert.equal(deliveries[String(target)].length, 1);
    assert.equal(deliveries[String(target)][0].card_id, "A069");
    assert.deepEqual(deliveries[String(target)][0].payload, {good: {good: "vegetable", amount: 1}});
  }
  assert.equal(Object.keys(deliveries).length, 3, "no other round spaces carry vegetables");

  const firstTarget = round + 4;
  const vegetableBefore = after.supply.vegetable;
  view = await drive(api, view, v => v.public.round === firstTarget && !v.decision, v => idleAction(v));
  assert.equal(view.public.players[0].supply.vegetable, vegetableBefore + 1,
    "the vegetable is collected at the start of round current+4");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.vegetable, vegetableBefore + 1);
    assert.ok(loaded.public.players[0].played_cards.includes("A069"));
  });
  assert.deepEqual(errors, []);
});
