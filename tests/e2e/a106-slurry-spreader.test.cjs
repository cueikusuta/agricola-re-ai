"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField, setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A106: Slurry Spreader grants 2 food for a last grain and 1 food for a last vegetable at harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A106", {food: 10, grain: 2, vegetable: 2, wood: 6});
  const ctx = await start(t, {cardIds: ["A106", "E2E_SETUP_A106"], definitions: {E2E_SETUP_A106: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A106");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A106");
  assert.ok(view.public.players[0].played_cards.includes("A106"));

  for (let i = 0; i < 2; i++) {
    view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
    const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  const emptyFields = view.public.players[0].farm
    .map((cell, index) => isField(cell) && cell.tile.Field.crop === null ? index : -1)
    .filter(index => index >= 0);
  const [grainCell, vegetableCell] = emptyFields;
  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: grainCell, crop: "grain", extra: false}], baking: []}},
  });
  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: vegetableCell, crop: "vegetable", extra: false}], baking: []}},
  });
  assert.equal(view.public.players[0].farm[grainCell].tile.Field.remaining, 2);
  assert.equal(view.public.players[0].farm[vegetableCell].tile.Field.remaining, 2);

  let firstHarvest = null;
  let lastPreview = null;
  let lastFamily = null;
  for (let guard = 0; guard < 300 && !lastPreview; guard++) {
    if (view.harvest) {
      const remaining = view.public.players[0].farm[grainCell].tile.Field.remaining;
      if (remaining === 2) {
        firstHarvest = view;
        assert.equal(view.harvest.preview.players[0].supply.food,
          view.public.players[0].supply.food,
          "the first harvest does not take the last crop, so A106 grants nothing");
        view = await finishHarvestApi(api, view);
        assert.equal(view.public.players[0].supply.food,
          firstHarvest.harvest.preview.players[0].supply.food
            - 2 * firstHarvest.harvest.preview.players[0].family,
          "the settled food after feeding matches the first-harvest preview");
        continue;
      }
      const previewFood = view.harvest.preview.players[0].supply.food;
      const family = view.harvest.preview.players[0].family;
      assert.equal(previewFood, view.public.players[0].supply.food + 3,
        "A106 grants 2 food for the last grain and 1 food for the last vegetable");
      view = await finishHarvestApi(api, view);
      assert.equal(view.public.players[0].supply.food, previewFood - 2 * family,
        "the A106 food survives the harvest feeding in the settled state");
      lastPreview = previewFood;
      lastFamily = family;
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(firstHarvest && lastPreview, "two harvests were observed");
  const settledFood = view.public.players[0].supply.food;
  assert.equal(settledFood, lastPreview - 2 * lastFamily);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A106"));
    assert.equal(loaded.public.players[0].supply.food, settledFood,
      "the settled A106 food is restored after reload");
    assert.equal(loaded.public.players[0].supply.grain, view.public.players[0].supply.grain);
    assert.equal(loaded.public.players[0].supply.vegetable, view.public.players[0].supply.vegetable);
  });
  assert.deepEqual(errors, []);
});
