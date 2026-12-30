"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("C168: Animal Catcher offers the Day Laborer animal replacement in the Web", {
  timeout: 300000,
  todo: "Web の after_worker_optional 許可リストに C168 の c168_day_laborer_animals が無く、日雇い使用後に decision が提示されない",
}, async t => {
  const setup = richSetup("E2E_SETUP_C168");
  const ctx = await start(t, {players: 4, cardIds: ["C168", "E2E_SETUP_C168"], definitions: {E2E_SETUP_C168: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_C168") && !v.decision,
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_C168");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C168") && !v.decision,
    idle, 400);
  view = await playOccupation(ctx, "C168");
  assert.ok(view.public.players[0].played_cards.includes("C168"));
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  const response = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.decision?.source_card, "C168",
    "the optional animal replacement offer is presented");
  assert.deepEqual(errors, []);
});
