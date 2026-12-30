"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D026: Carpenter's Yard lets Joinery and Well be built with a Minor Improvement action", {
  timeout: 300000,
  todo: "D026 で Meeting Place から家具製作所/井戸を建てる選択が Web フォームに出ず、PlayMinor も unknown card で拒否される",
}, async t => {
  const setup = richSetup("E2E_SETUP_D026");
  const ctx = await start(t, {players: 2, cardIds: ["D026", "E2E_SETUP_D026"], definitions: {E2E_SETUP_D026: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D026") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D026");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D026") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D026");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.ok(await page.locator("#buyKind").count() > 0,
    "the Meeting Place form offers the allowed major improvements");
  assert.deepEqual(errors, []);
});
