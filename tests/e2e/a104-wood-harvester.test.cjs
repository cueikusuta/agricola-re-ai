"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const NON_WOOD = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "farmland"];

test("A104: Wood Harvester grants 1 food per wood accumulation space holding at least 3 wood at harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A104", {food: 6, wood: 4});
  const ctx = await start(t, {cardIds: ["A104", "E2E_SETUP_A104"], definitions: {E2E_SETUP_A104: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A104");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A104");
  assert.ok(view.public.players[0].played_cards.includes("A104"));

  let harvestView = null;
  for (let guard = 0; guard < 200; guard++) {
    if (view.harvest) { harvestView = view; break; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const space = NON_WOOD.find(id => view.legal.includes(id));
    assert.ok(space, `no non-wood action at round ${view.public.round}`);
    if (space === "farmland") {
      const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
      view = await api("/api/play", {space, detail: {Plow: {cell}}});
    } else {
      view = await api("/api/play", {space, detail: "None"});
    }
  }
  assert.ok(harvestView, "the round-4 harvest starts");
  assert.equal(harvestView.public.round, 4);
  assert.equal(harvestView.public.accumulations.forest, 3, "Forest holds exactly the 3+ wood threshold");
  const previewFood = harvestView.harvest.preview.players[0].supply.food;
  assert.equal(previewFood, harvestView.public.players[0].supply.food + 1,
    "A104 adds 1 food for the wood accumulation space holding 3+ wood");
  const finished = await finishHarvestApi(api, harvestView);
  assert.equal(finished.public.players[0].supply.food,
    previewFood - 2 * harvestView.harvest.preview.players[0].family,
    "the A104 food survives feeding");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A104"));
  });
  assert.deepEqual(errors, []);
});
