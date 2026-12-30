"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C027: Blueprint lets the owner buy Joinery/Pottery/Basketmaker's Workshop with a minor improvement action for 1 less stone", {
  timeout: 360000,
  todo: "the Meeting Place UI only offers major purchases for D131; C027's additional major candidates are not exposed",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C027", {food: 20, wood: 6, stone: 6, clay: 4, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C027", "E2E_SETUP_C027"],
    definitions: {E2E_SETUP_C027: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C027");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("meeting_place") &&
      !v.decision && !v.harvest);
  view = await playMinor(ctx, "C027");
  assert.ok(view.public.players[0].played_cards.includes("C027"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 400);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.ok(await ctx.page.locator("#buyKind").count() > 0,
    "the Meeting Place form offers C027's major-improvement purchase");
  await ctx.page.locator("#buyKind").selectOption("major");
  await ctx.page.locator("#d131Major").selectOption("joinery");
  const before = view.public.players[0];
  const bought = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  const after = bought.view.public.players[0];
  assert.ok(after.improvements.includes("joinery"), "Joinery is bought with the minor action");
  assert.equal(after.supply.stone, before.supply.stone - 1,
    "Blueprint reduces the stone cost of Joinery by 1");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].improvements.includes("joinery"));
  });
  assert.deepEqual(errors, []);
});
