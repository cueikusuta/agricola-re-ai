"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation, isField} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A113: Heresy Teacher adds 1 vegetable below each 3+ grain field without vegetables on Lessons", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A113", {wood: 6, clay: 2, food: 16, grain: 3});
  setup.effects.push({OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}});
  const ctx = await start(t, {cardIds: ["A113", "E2E_SETUP_A113"], definitions: {E2E_SETUP_A113: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A113");
  const field = view.public.players[0].farm.findIndex(cell => isField(cell));
  assert.ok(field >= 0, "the setup plows one field");

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view,
    v => v.public.round >= 5 && v.legal.includes("grain_utilization") && !v.decision,
    v => idleAction(v));
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell: field, crop: "grain", extra: false}], baking: []}},
  });
  assert.equal(view.public.players[0].farm[field].tile.Field.crop, "grain");
  assert.ok(view.public.players[0].farm[field].tile.Field.remaining >= 3, "the field holds 3+ grain");

  view = await drive(api, view, v => v.public.round >= 5 && v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A113");
  assert.ok(view.public.players[0].played_cards.includes("A113"));
  assert.equal(view.public.players[0].farm[field].tile.Field.crop, "grain", "the grain stays on top");
  assert.equal(view.public.players[0].under_crop_overlay?.under_vegetables?.[String(field)], 1,
    "1 vegetable is placed below the grain on the matching field");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].under_crop_overlay?.under_vegetables?.[String(field)], 1);
    assert.ok(loaded.public.players[0].played_cards.includes("A113"));
  });
  assert.deepEqual(errors, []);
});
