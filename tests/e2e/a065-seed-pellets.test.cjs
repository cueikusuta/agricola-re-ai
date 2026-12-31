"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation, isField} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A065: Seed Pellets grants 1 grain before an unconditional Sow action", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A065", {wood: 8, food: 14});
  const ctx = await start(t, {cardIds: ["A065", "E2E_SETUP_A065"], definitions: {E2E_SETUP_A065: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A065");
  for (let plowed = 0; plowed < 3; plowed++) {
    view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
    const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
    assert.ok(cell >= 0, "an empty farm cell is available");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    assert.ok(isField(view.public.players[0].farm[cell]), "the cell was plowed");
  }
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const fieldCell = view.public.players[0].farm.findIndex(isField);
  assert.equal(view.public.players[0].supply.grain, 0, "the owner has no grain before the Sow");
  view = await playMinor(ctx, "A065");
  assert.ok(view.public.players[0].played_cards.includes("A065"));

  view = await drive(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) && !v.decision,
    v => idleAction(v));
  await reload();
  const before = view.public.players[0].supply.grain;
  assert.equal(before, 0);
  const action = view.legal.includes("grain_utilization")
    ? {space: "grain_utilization", detail: {Sow: {plantings: [{cell: fieldCell, crop: "grain", extra: false}], bake: 0}}}
    : {space: "cultivation", detail: {Cultivate: {plow: null, plantings: [{cell: fieldCell, crop: "grain", extra: false}]}}};
  view = await api("/api/play", action);
  const after = view.public.players[0];
  assert.equal(after.supply.grain, 0, "the granted grain paid for the same Sow");
  assert.equal(after.farm[fieldCell].tile.Field.crop, "grain", "the field now holds grain");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].farm[fieldCell].tile.Field.crop, "grain");
    assert.equal(loaded.public.players[0].supply.grain, 0);
  });
  assert.deepEqual(errors, []);
});
