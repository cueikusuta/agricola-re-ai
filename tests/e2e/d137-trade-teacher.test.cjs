"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

// D137 交易教師 (Trade Teacher): after using Lessons, may buy up to 2
// different goods (grain/stone/sheep/boar for 1 food; cattle/vegetable for 2).
test("D137: using Lessons offers the optional two-different-goods purchase", {
  timeout: 300000,
  todo: "授業（レッスン）の after-worker SpendResource オファーが Web で提示されず decision null のまま",
}, async t => {
  const setup = richSetup("E2E_SETUP_D137");
  const second = {id: "E2E_SECOND_D137", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D137", "E2E_SETUP_D137", "E2E_SECOND_D137"],
    definitions: {E2E_SETUP_D137: setup, E2E_SECOND_D137: second},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D137"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D137");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D137") && v.hand.includes("E2E_SECOND_D137") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D137");
  assert.ok(view.public.players[0].played_cards.includes("D137"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("E2E_SECOND_D137") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "E2E_SECOND_D137");
  assert.equal(view.decision?.type, "spend_resource",
    "the optional Trade Teacher purchase is presented after Lessons");
  assert.equal(view.decision.source_card, "D137");
  assert.deepEqual(errors, []);
});
