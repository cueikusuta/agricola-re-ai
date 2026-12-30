"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

// D073 補給ボート (Supply Boat): after using Fishing, may pay 1 food for 1
// grain or 3 food for 1 vegetable.
test("D073: using Fishing offers the optional grain/vegetable purchase", {
  timeout: 300000,
  todo: "漁の after-worker SpendResource オファーが Web で提示されず decision null のまま（1食料→小麦1／3食料→野菜1を購入できない）",
}, async t => {
  const setup = richSetup("E2E_SETUP_D073");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D073", "E2E_SETUP_D073"],
    definitions: {E2E_SETUP_D073: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D073"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D073");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D073") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "D073");
  assert.ok(view.public.players[0].played_cards.includes("D073"));
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.equal(view.decision?.type, "spend_resource",
    "the optional Supply Boat purchase is presented after Fishing");
  assert.equal(view.decision.source_card, "D073");
  assert.deepEqual(errors, []);
});
