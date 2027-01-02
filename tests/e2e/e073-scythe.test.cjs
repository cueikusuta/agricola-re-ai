"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const isField = cell => cell.tile === "Field" ||
  (cell.tile && typeof cell.tile === "object" && Object.prototype.hasOwnProperty.call(cell.tile, "Field"));

// E073 大鎌 (Scythe): cost 1 wood. During each harvest field phase, may choose
// exactly one field and harvest all goods planted in it.
test("E073: the harvest detail form offers choosing one field to harvest completely", {
  timeout: 300000,
  todo: "収穫フォームに E073 の畑1枚を全収穫する任意選択がなく、HarvestPlan を指定できない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E073", "E2E_SETUP_E073"],
    definitions: {E2E_SETUP_E073: richOccupation("E2E_SETUP_E073")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E073"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E073");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const cell = owner(view).farm.findIndex(item => item.tile === "Empty" && !item.stable);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && owner(v).supply.grain >= 1,
    idle, 700);
  const fieldCell = owner(view).farm.findIndex(isField);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: [{cell: fieldCell, crop: "grain", extra: false}], bake: 0}},
  });
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E073"),
    idle, 700);
  view = await playMinor(ctx, "E073");
  assert.ok(owner(view).played_cards.includes("E073"));

  for (let step = 0; step < 80 && !view.harvest; step++) {
    const action = idle(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  await ctx.reload();
  await page.waitForFunction(() => state?.harvest && !busy);
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const text = await page.locator("#editor").innerText();
  assert.ok(text.includes("大鎌") || await page.locator("#e073Field").count() > 0,
    "the harvest detail form offers the Scythe field choice");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E073"));
  });
  assert.deepEqual(errors, []);
});
