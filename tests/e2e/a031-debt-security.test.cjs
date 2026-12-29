"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A031: Debt Security adds 1 point per major improvement capped by unused spaces", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A031", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 5}},
      {OnPlayGain: {good: "clay", amount: 10}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 6}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A031", "E2E_SETUP_A031"], definitions: {E2E_SETUP_A031: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A031");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play",
    {space: "major_improvement", detail: {Buy: {improvement: "well", instant_bake: 0}}});
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.standings.scores[0];
  assert.equal(before.categories.card_bonus, 0);
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A031");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.standings.scores[0];
  assert.equal(after.categories.card_bonus, 1, "1 major improvement point");
  assert.equal(after.total, before.total + 1);
  assert.ok(played.view.public.players[0].played_cards.includes("A031"));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
