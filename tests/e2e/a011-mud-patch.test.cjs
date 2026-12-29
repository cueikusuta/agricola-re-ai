"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A011: Mud Patch gains 1 boar and lets each unplanted field hold 1 boar", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A011", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
      {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A011", "E2E_SETUP_A011"], definitions: {E2E_SETUP_A011: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A011");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const fields = view.public.players[0].farm.filter(c => c.tile && c.tile.Field);
  assert.equal(fields.length, 2);
  assert.equal(fields.every(c => !c.tile.Field.crop), true, "both fields are unplanted");
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A011");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const player = played.view.public.players[0];
  assert.equal(player.pet, "boar", "on play gains 1 boar");
  const holding = player.card_animal_holdings.find(h => h.card_id === "A011");
  assert.ok(holding, "A011 adds an animal-holding slot");
  assert.equal(holding.capacity, "per_unplanted_field");
  assert.ok(player.played_cards.includes("A011"));
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.pet, "boar");
    assert.ok(restored.card_animal_holdings.some(h => h.card_id === "A011"));
  });
  assert.deepEqual(errors, []);
});
