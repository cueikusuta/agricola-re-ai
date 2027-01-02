"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation, isField} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A112: Scythe Worker gains 1 grain on play and 1 extra grain per grain field at harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A112", {wood: 8, clay: 4, food: 16, grain: 2});
  setup.effects.push({OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}});
  const ctx = await start(t, {cardIds: ["A112", "E2E_SETUP_A112"], definitions: {E2E_SETUP_A112: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A112");
  const field = view.public.players[0].farm.findIndex(cell => isField(cell));
  assert.ok(field >= 0, "the setup plows one field");
  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const grainBefore = view.public.players[0].supply.grain;
  view = await playOccupation(ctx, "A112");
  assert.ok(view.public.players[0].played_cards.includes("A112"));
  assert.equal(view.public.players[0].supply.grain, grainBefore + 1, "playing A112 grants 1 grain");

  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: field, crop: "grain", extra: false}], baking: []}},
  });
  assert.equal(view.public.players[0].farm[field].tile.Field.crop, "grain");

  let harvestView = null;
  for (let guard = 0; guard < 200; guard++) {
    if (view.harvest) { harvestView = view; break; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(harvestView, "a harvest starts");
  assert.equal(harvestView.public.round, 4);
  assert.equal(harvestView.public.players[0].farm.filter(cell => cell.tile?.Field?.crop === "grain").length, 1);
  const preview = harvestView.harvest.preview.players[0].supply;
  assert.equal(preview.grain, harvestView.public.players[0].supply.grain + 2,
    "the harvest adds 1 grain from the field and 1 extra grain from A112");
  const finished = await finishHarvestApi(api, harvestView);
  assert.equal(finished.public.players[0].supply.grain, preview.grain,
    "the A112 grain survives the feeding phase");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A112"));
    assert.equal(loaded.public.players[0].supply.grain, finished.public.players[0].supply.grain);
  });
  assert.deepEqual(errors, []);
});
