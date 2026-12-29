"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A021: Family Friendly Home grows the family and gains 1 food after building rooms", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A021", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 12}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 8}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 4}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A021", "E2E_SETUP_A021"], definitions: {E2E_SETUP_A021: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A021");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A021");
  assert.ok(view.public.players[0].played_cards.includes("A021"));
  view = await drive(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  const cell = before.farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  const after = view.public.players[0];
  assert.equal(after.family, before.family + 1, "the extra Family Growth action is applied");
  assert.equal(after.supply.food, before.supply.food + 1, "and 1 food is gained");
  assert.equal(after.farm.filter(c => c.tile === "Room").length, 3);
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.family, after.family);
    assert.equal(restored.supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
