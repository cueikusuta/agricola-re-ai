"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation} = require("./support/verify.cjs");

test("E116: Fir Cutter gains 1 food on play and wood when using an animal space on the 2nd worker", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E116"], ["E116"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  const before = view.public.players[0];
  const played = await playOccupation(api, page, ctx, "E116");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("E116"));
  assert.equal(after.supply.food, before.supply.food + 1, "immediate 1 food");

  // Scope: family 2 can reach worker ordinals 1 and 2 only; both give 1 wood.
  // The 3rd+ worker tiers (2/2/3 wood) are not exercised by this test.
  view = await advanceUntil(api, played, v => v.legal.includes("sheep_market") && !v.decision);
  await reload();
  assert.equal(view.public.workers_placed[0], 1,
    "the owner has placed one worker this round, so the sheep market is the 2nd worker");
  const beforeSheep = view.public.players[0];
  await ctx.openSpace("sheep_market");
  await page.locator("#pet").check();
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  const afterSheep = worked.view.public.players[0];
  assert.equal(afterSheep.supply.wood, beforeSheep.supply.wood + 1,
    "the 2nd worker on an animal accumulation space gives 1 wood");
  assert.equal(afterSheep.pet, "sheep");
  assert.deepEqual(errors, []);
});
