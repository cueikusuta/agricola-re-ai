"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField, setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A071: Clearing Spade offers a free crop move from a 2+ crop field to an empty field", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A071", {wood: 6, food: 16, grain: 2});
  const ctx = await start(t, {cardIds: ["A071", "E2E_SETUP_A071"], definitions: {E2E_SETUP_A071: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A071");
  const fieldCells = [];
  for (let index = 0; index < 2; index++) {
    view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
    const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    assert.ok(isField(view.public.players[0].farm[cell]));
    fieldCells.push(cell);
  }
  view = await drive(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) && !v.decision && v.public.players[0].supply.grain >= 1,
    v => idleAction(v));
  const sow = view.legal.includes("grain_utilization")
    ? {space: "grain_utilization", detail: {Sow: {plantings: [{cell: fieldCells[0], crop: "grain", extra: false}], bake: 0}}}
    : {space: "cultivation", detail: {Cultivate: {plow: null, plantings: [{cell: fieldCells[0], crop: "grain", extra: false}]}}};
  view = await api("/api/play", sow);
  assert.equal(view.public.players[0].farm[fieldCells[0]].tile.Field.crop, "grain");
  assert.ok(view.public.players[0].farm[fieldCells[0]].tile.Field.remaining >= 2, "the source field holds 2+ crops");
  assert.equal(isField(view.public.players[0].farm[fieldCells[1]]), true, "the target field stays empty");

  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A071");
  assert.ok(view.public.players[0].played_cards.includes("A071"));
  if (view.harvest) view = await finishHarvestApi(api, view);
  await reload();
  const hints = await page.evaluate(() => state.free_action_hints);
  assert.ok((hints?.crop_moves?.length ?? 0) >= 1, "the browser offers A071's free crop move");
  const move = hints.crop_moves[0].CardAnytime;
  assert.equal(move.card_id, "A071");
  assert.equal(move.payload.move_crop.from_field, fieldCells[0]);
  assert.equal(move.payload.move_crop.to_field, fieldCells[1]);
  const sourceBefore = view.public.players[0].farm[fieldCells[0]].tile.Field.remaining;
  assert.ok(sourceBefore >= 2, "the source field still holds 2+ crops after the harvest");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("crop-move:0");
  const moved = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(moved.ok, true, moved.text);
  const after = moved.view.public.players[0];
  assert.equal(after.farm[fieldCells[0]].tile.Field.remaining, sourceBefore - 1, "one crop left the source field");
  assert.equal(after.farm[fieldCells[1]].tile.Field.crop, "grain", "the target field now holds the moved crop");
  assert.equal(after.farm[fieldCells[1]].tile.Field.remaining, 1);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].farm[fieldCells[0]].tile.Field.remaining, sourceBefore - 1);
    assert.equal(loaded.public.players[0].farm[fieldCells[1]].tile.Field.crop, "grain");
    assert.ok(loaded.public.players[0].played_cards.includes("A071"));
  });
  assert.deepEqual(errors, []);
});
