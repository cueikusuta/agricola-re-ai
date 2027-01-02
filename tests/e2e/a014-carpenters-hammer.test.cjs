"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A014: Carpenter's Hammer discounts building 2 or more rooms at once", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A014", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 9}},
      {OnPlayGain: {good: "reed", amount: 2}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A014", "E2E_SETUP_A014"], definitions: {E2E_SETUP_A014: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A014");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A014");
  assert.ok(view.public.players[0].played_cards.includes("A014"));
  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  assert.equal(before.supply.wood, 8);
  assert.equal(before.supply.reed, 2);
  const cells = before.farm.map((c, i) => c.tile === "Empty" ? i : -1).filter(i => i >= 0).slice(0, 2);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: cells, stables: []}}});
  const after = view.public.players[0];
  assert.equal(after.farm.filter(c => c.tile === "Room").length, 4, "two rooms were built");
  assert.equal(after.supply.wood, 0, "2 wood discount on 5+5 wood");
  assert.equal(after.supply.reed, 0, "2 reed discount on 2+2 reed");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.wood, 0);
    assert.equal(restored.supply.reed, 0);
    assert.equal(restored.farm.filter(c => c.tile === "Room").length, 4);
  });
  assert.deepEqual(errors, []);
});
