"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A109: Small Trader grants 3 food when playing a minor improvement via the Major Improvement action", {
  timeout: 180000,
}, async t => {
  const minor = {id: "E2E_MINOR_A109", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A109", "E2E_MINOR_A109"],
    definitions: {E2E_MINOR_A109: minor},
  });
  const {errors, page, api, reload} = ctx;
  let view = await playOccupation(ctx, "A109");
  assert.ok(view.public.players[0].played_cards.includes("A109"));

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0].supply.food;
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("minor");
  await page.locator("#minor").selectOption("E2E_MINOR_A109");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("E2E_MINOR_A109"));
  assert.equal(after.supply.food, before + 3,
    "A109 grants 3 food when the minor is played through the Major Improvement action");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A109"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});

test("A109: Small Trader does not grant food when the minor is played at Meeting Place", {
  timeout: 180000,
}, async t => {
  const minor = {id: "E2E_MINOR_A109_M", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A109", "E2E_MINOR_A109_M"],
    definitions: {E2E_MINOR_A109_M: minor},
  });
  const {errors, api} = ctx;
  let view = await playOccupation(ctx, "A109");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: "E2E_MINOR_A109_M"}}});
  assert.ok(view.public.players[0].played_cards.includes("E2E_MINOR_A109_M"));
  assert.equal(view.public.players[0].supply.food, before,
    "Meeting Place is a minor-only action, so A109 grants nothing");
  assert.deepEqual(errors, []);
});
