"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A024: Threshing Board adds a bake-bread action after Farmland", {
  timeout: 150000,
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A024_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 8}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 5}},
      {OnPlayGain: {good: "grain", amount: 2}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A024_2", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A024", "E2E_SETUP_A024_1", "E2E_SETUP_A024_2"],
    definitions: {E2E_SETUP_A024_1: setup1, E2E_SETUP_A024_2: setup2},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A024_1");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play",
    {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A024_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A024");
  assert.ok(view.public.players[0].played_cards.includes("A024"));
  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  assert.equal(before.supply.grain, 2);
  const cell = before.farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  const after = view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain - 2, "the extra bake-bread action used the grain");
  assert.equal(after.supply.food, before.supply.food + 4, "2 grain baked with the Fireplace for 4 food");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.grain, after.supply.grain);
    assert.equal(restored.supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
