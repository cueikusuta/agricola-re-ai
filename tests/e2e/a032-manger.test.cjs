"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A032: Manger scores 1 bonus point for a 6-space pasture", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A032", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 24}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A032", "E2E_SETUP_A032"], definitions: {E2E_SETUP_A032: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A032");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2, 3, 6, 7, 8]]}}});
  assert.equal(view.public.players[0].pastures[0].cells.length, 6);
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.standings.scores[0];
  assert.equal(before.categories.card_bonus, 0);
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A032");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.standings.scores[0];
  assert.equal(after.categories.card_bonus, 1, "6 pasture spaces score 1 bonus point");
  assert.equal(after.total, before.total + 1);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
    assert.equal(loaded.public.players[0].pastures[0].cells.length, 6);
  });
  assert.deepEqual(errors, []);
});
