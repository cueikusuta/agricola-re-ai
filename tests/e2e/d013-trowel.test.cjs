"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D013: Trowel exposes its anytime renovation to stone in the Web free actions", {
  timeout: 240000,
  todo: "D013 の anytime 石の家への改築は Web の無料アクション一覧に含まれず、画面から実行できない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D013");
  const ctx = await start(t, {players: 2, cardIds: ["D013", "E2E_SETUP_D013"], definitions: {E2E_SETUP_D013: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D013") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D013");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D013") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D013");
  assert.ok(view.public.players[0].played_cards.includes("D013"));
  await ctx.reload();
  const hints = await page.evaluate(() => state.free_action_hints);
  assert.ok(JSON.stringify(hints).includes("D013"), "the anytime renovation is offered in free actions");
  assert.deepEqual(errors, []);
});
