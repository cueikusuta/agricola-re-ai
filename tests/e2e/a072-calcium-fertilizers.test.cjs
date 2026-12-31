"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField, setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A072: Calcium Fertilizers adds 1 crop to single-crop fields after a quarry use", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A072", {wood: 8, food: 8, grain: 2, vegetable: 2, stone: 1});
  const ctx = await start(t, {cardIds: ["A072", "E2E_SETUP_A072"], definitions: {E2E_SETUP_A072: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A072");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A072");
  assert.ok(view.public.players[0].played_cards.includes("A072"));

  for (let i = 0; i < 2; i++) {
    view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
    const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  const emptyFields = view.public.players[0].farm
    .map((cell, index) => isField(cell) && cell.tile.Field.crop === null ? index : -1)
    .filter(index => index >= 0);
  assert.equal(emptyFields.length, 2, "two empty fields were plowed");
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
  const before = view.public.players[0];
  assert.equal(before.farm[grainCell].tile.Field.remaining, 2);
  assert.equal(before.farm[vegetableCell].tile.Field.remaining, 2);

  view = await drive(api, view,
    v => (v.legal.includes("western_quarry") || v.legal.includes("eastern_quarry")) && !v.decision,
    v => idleAction(v));
  const quarry = view.legal.includes("western_quarry") ? "western_quarry" : "eastern_quarry";
  const stoneBefore = view.public.players[0].supply.stone;
  view = await api("/api/play", {space: quarry, detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.farm[grainCell].tile.Field.remaining, 3,
    "the single-crop grain field gains 1 crop from the quarry use");
  assert.equal(after.farm[vegetableCell].tile.Field.remaining, 2,
    "the vegetable field is already at the field stack cap and stays unchanged");
  assert.equal(after.supply.stone, stoneBefore + 1, "the quarry use itself still grants 1 stone");

  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.ok(restored.played_cards.includes("A072"));
    assert.equal(restored.farm[grainCell].tile.Field.remaining, 3);
  });
  assert.deepEqual(errors, []);
});
