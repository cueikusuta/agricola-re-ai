"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const isField = cell => cell.tile === "Field" ||
  (cell.tile && typeof cell.tile === "object" && Object.prototype.hasOwnProperty.call(cell.tile, "Field"));

// E079 土起こしシャベル (Field Spade): cost 1 wood. Each time you sow in at least
// one field, gain 1 stone.
test("E079: sowing one field pays 1 stone", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E079", "E2E_SETUP_E079"],
    definitions: {E2E_SETUP_E079: richOccupation("E2E_SETUP_E079")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E079"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E079");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const cell = owner(view).farm.findIndex(item => item.tile === "Empty" && !item.stable);
  assert.ok(cell >= 0, "an empty farmyard cell exists");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E079"),
    idle, 600);
  const woodBefore = owner(view).supply.wood;
  view = await playMinor(ctx, "E079");
  assert.ok(owner(view).played_cards.includes("E079"));
  assert.equal(owner(view).supply.wood, woodBefore - 1, "pays 1 wood");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && owner(v).supply.grain >= 1 &&
      owner(v).farm.some(isField),
    idle, 800);
  const fieldCell = owner(view).farm.findIndex(isField);
  const stoneBefore = owner(view).supply.stone;
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await page.locator("#plants").fill(`${fieldCell}:小麦`);
  const sowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sowed.ok, true, sowed.text);
  assert.equal(owner(sowed.view).supply.stone, stoneBefore + 1,
    "sowing at least one field gains 1 stone");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E079"));
  });
  assert.deepEqual(errors, []);
});
