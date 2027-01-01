"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const NON_FISHING = ["day_laborer", "grain_seeds", "clay_pit", "reed_bank", "forest", "farmland"];

async function useFishingAt(ctx, view, match, gain) {
  const {api} = ctx;
  for (let guard = 0; guard < 80; guard++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const count = view.public.accumulations.fishing ?? 0;
    if (view.legal.includes("fishing") && match(count)) {
      const before = view.public.players[0];
      view = await api("/api/play", {space: "fishing", detail: "None"});
      const after = view.public.players[0];
      assert.equal(after.supply[gain], before.supply[gain] + 1,
        `fishing with ${count} food grants 1 ${gain}`);
      assert.equal(after.supply.food, before.supply.food + count, `${count} food is taken from Fishing`);
      return view;
    }
    const space = NON_FISHING.find(id => view.legal.includes(id));
    assert.ok(space, `no non-fishing action at round ${view.public.round}`);
    if (space === "farmland") {
      const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
      view = await api("/api/play", {space, detail: {Plow: {cell}}});
    } else {
      view = await api("/api/play", {space, detail: "None"});
    }
  }
  throw new Error("could not reach a fishing action with the required accumulation");
}

test("A103: Portmonger grants 1 vegetable/grain/reed for taking 1/2/3+ food from Fishing", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A103", {food: 8});
  const ctx = await start(t, {cardIds: ["A103", "E2E_SETUP_A103"], definitions: {E2E_SETUP_A103: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A103");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A103");
  assert.ok(view.public.players[0].played_cards.includes("A103"));

  view = await useFishingAt(ctx, view, n => n === 1, "vegetable");
  view = await useFishingAt(ctx, view, n => n === 2, "grain");
  view = await useFishingAt(ctx, view, n => n >= 3, "reed");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A103"));
  });
  assert.deepEqual(errors, []);
});
