"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D021: Recruitment offers Family Growth in place of a Minor Improvement action", {
  timeout: 300000,
  todo: "D021 の「小さい進歩の代わりに家族を増やす」入力を Web の Meeting Place フォームが提供していない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D021");
  const ctx = await start(t, {players: 2, cardIds: ["D021", "E2E_SETUP_D021"], definitions: {E2E_SETUP_D021: setup}});
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D021") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D021");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [roomCell], stables: []}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D021") && !v.decision,
    idle, 400);
  view = await playMinor(ctx, "D021");
  assert.ok(view.public.players[0].played_cards.includes("D021"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.match(await page.locator("#fields").textContent(), /家族を増やす/,
    "the Web Meeting Place form offers the D021 family growth substitute");
  assert.deepEqual(errors, []);
});
