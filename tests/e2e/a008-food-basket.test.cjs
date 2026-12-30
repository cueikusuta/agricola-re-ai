"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, leftNeighborHand, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A008: Food Basket with 2 occupations and 2 improvements gains 1 grain and 1 vegetable", {
  timeout: 180000,
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A008_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "reed", amount: 3}},
      {OnPlayGain: {good: "wood", amount: 3}},
      {OnPlayGain: {good: "clay", amount: 3}},
      {OnPlayGain: {good: "stone", amount: 3}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A008_2", kind: "occupation", cost: [], points: 0, effects: []};
  const minor1 = {id: "E2E_MINOR_A008_1", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const minor2 = {id: "E2E_MINOR_A008_2", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const definitions = {
    E2E_SETUP_A008_1: setup1, E2E_SETUP_A008_2: setup2,
    E2E_MINOR_A008_1: minor1, E2E_MINOR_A008_2: minor2,
  };
  const ctx = await start(t, {
    cardIds: ["A008", "E2E_SETUP_A008_1", "E2E_SETUP_A008_2", "E2E_MINOR_A008_1", "E2E_MINOR_A008_2"],
    definitions,
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A008_1");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "E2E_MINOR_A008_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A008_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "E2E_MINOR_A008_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.played_cards.filter(id => id.startsWith("E2E_")).length, 4);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A008");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.reed, before.supply.reed - 1, "1 reed cost");
  assert.equal(after.supply.grain, before.supply.grain + 1);
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1);
  assert.equal(after.played_cards.includes("A008"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "A008").length, 1, "the left neighbour's hand receives A008");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
    assert.equal(loaded.public.players[0].played_cards.includes("A008"), false);
  });
  assert.deepEqual(errors, []);
});
