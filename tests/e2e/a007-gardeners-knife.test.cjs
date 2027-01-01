"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {leftNeighborHand, playOccupation: playOccupationUi, saveReload, start} = require("./support/verify-batch2.cjs");
const {advanceUntil} = require("./support/verify.cjs");

test("A007: Gardener's Knife gains 1 food per grain field and 1 grain per vegetable field", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A007", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 4}},
      {OnPlayGain: {good: "grain", amount: 2}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: 1}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A007", "E2E_SETUP_A007"], definitions: {E2E_SETUP_A007: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupationUi(ctx, "E2E_SETUP_A007");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  const before = view.public.players[0];
  assert.equal(before.farm.filter(c => c.tile && c.tile.Field && c.tile.Field.crop === "grain").length, 1);
  assert.equal(before.farm.filter(c => c.tile && c.tile.Field && c.tile.Field.crop === "vegetable").length, 1);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A007");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.food, before.supply.food + 1, "1 food from one growing grain field");
  assert.equal(after.supply.grain, before.supply.grain + 1, "1 grain from one growing vegetable field");
  assert.equal(after.played_cards.includes("A007"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "A007").length, 1, "the left neighbour's hand receives A007");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.equal(loaded.public.players[0].played_cards.includes("A007"), false);
  });
  assert.deepEqual(errors, []);
});
