"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCells, fields, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C018: Roll-Over Plow discards a cultivated field's goods and plows one field at any time", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C018", {food: 20, grain: 4, wood: 8}, [
    {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C018", "E2E_SETUP_C018"],
    definitions: {E2E_SETUP_C018: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C018");
  const cells = fieldCells(view.public.players[0]);
  assert.equal(cells.length, 3, "three empty fields are plowed");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"), 600);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  assert.equal(fields(view.public.players[0]).filter(cell => cell.tile.Field.crop === "grain").length, 3,
    "three cultivated (planted) fields stand");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") &&
      fields(v.public.players[0]).filter(cell => cell.tile.Field.crop === "grain").length >= 3, 400);
  view = await playMinor(ctx, "C018");
  assert.ok(view.public.players[0].played_cards.includes("C018"));
  const actions = view.free_action_hints?.c018_clear_field_and_plow ?? [];
  assert.ok(actions.length > 0, "the Web exposes C018's anytime action");
  const planted = fields(view.public.players[0]);
  assert.equal(planted.length, 3);
  const index = actions.findIndex(action => {
    const payload = action.CardAnytime?.payload?.field_clear_and_plow;
    if (!payload) return false;
    const clear = view.public.players[0].farm[payload.clear_field];
    const target = view.public.players[0].farm[payload.plow_cell];
    return clear.tile.Field.crop === "grain" && target.tile === "Empty" && !target.stable;
  });
  assert.ok(index >= 0, "a legal field-clear-and-plow action is offered");
  const chosen = actions[index].CardAnytime.payload.field_clear_and_plow;
  const beforeCount = fields(view.public.players[0]).length;

  await ctx.reload();
  const free = ctx.page.locator("#free");
  assert.equal(await free.isEnabled(), true, "the free action button is available");
  await free.click();
  await ctx.page.locator("#freeKind").selectOption("c018-clear-plow:" + index);
  const used = await ctx.uiPost("/api/free", () => ctx.page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  const after = used.view.public.players[0];
  assert.equal(fields(after).length, beforeCount + 1, "one extra field is plowed");
  assert.equal(after.farm[chosen.clear_field].tile.Field.crop, null,
    "the cultivated field's goods are discarded");
  assert.equal(after.farm[chosen.clear_field].tile.Field.remaining, 0);
  assert.equal(after.farm[chosen.plow_cell].tile.Field.crop, null);
  assert.equal(after.farm[chosen.plow_cell].tile.Field.remaining, 0);
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public.players[0].farm[chosen.clear_field].tile,
      after.farm[chosen.clear_field].tile);
    assert.deepEqual(loaded.public.players[0].farm[chosen.plow_cell].tile,
      after.farm[chosen.plow_cell].tile);
  });
  assert.deepEqual(errors, []);
});
