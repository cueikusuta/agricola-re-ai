"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A033: Big Country grants 2 food and 1 point per remaining round on a full farmyard", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A033", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 4}},
      {OnPlayPlowField: {fields: 13, adjacent: false, vegetable_only: false}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A033", "E2E_SETUP_A033"], definitions: {E2E_SETUP_A033: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A033");
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Empty").length, 0,
    "every farmyard space is used");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  const beforeScore = view.standings.scores[0].total;
  const remaining = 14 - view.public.round;
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A033");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 2 * remaining,
    "2 food per unstarted round");
  assert.equal(played.view.standings.scores[0].total, beforeScore + remaining,
    "1 point per unstarted round");
  assert.ok(after.played_cards.includes("A033"));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.standings.scores[0].total, played.view.standings.scores[0].total);
  });
  assert.deepEqual(errors, []);
});
