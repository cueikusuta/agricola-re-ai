"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A012: Drinking Trough adds 2 capacity to every pasture", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A012", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 3}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A012", "E2E_SETUP_A012"], definitions: {E2E_SETUP_A012: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A012");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A012");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay - 1, "1 clay cost");
  assert.equal(after.pasture_capacity_bonus, before.pasture_capacity_bonus + 2,
    "each pasture holds 2 more animals");
  assert.ok(after.played_cards.includes("A012"));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pasture_capacity_bonus, after.pasture_capacity_bonus);
  });
  assert.deepEqual(errors, []);
});
