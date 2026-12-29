"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A038: Wool Blankets scores 3 bonus points in a wooden house with 5 sheep", {
  timeout: 150000,
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A038_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 24}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const setup2 = {
    id: "E2E_SETUP_A038_2", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 5}}],
  };
  const ctx = await start(t, {
    cardIds: ["A038", "E2E_SETUP_A038_1", "E2E_SETUP_A038_2"],
    definitions: {E2E_SETUP_A038_1: setup1, E2E_SETUP_A038_2: setup2},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A038_1");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2, 6, 7]]}}});
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A038_2");
  const player = view.public.players[0];
  assert.equal(player.pastures[0].quantity, 5, "five sheep are kept in the 4-space pasture");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.standings.scores[0];
  assert.equal(before.categories.card_bonus, 0);
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A038");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.standings.scores[0];
  assert.equal(after.categories.card_bonus, 3, "wooden house gives 3 bonus points");
  assert.equal(after.total, before.total + 3);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 3);
    assert.equal(loaded.public.players[0].pastures[0].quantity, 5);
  });
  assert.deepEqual(errors, []);
});
