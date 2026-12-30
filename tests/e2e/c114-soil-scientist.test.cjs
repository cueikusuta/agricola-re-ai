"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C114: Soil Scientist offers its clay/stone accumulation exchange after using a clay pit", {
  timeout: 240000,
  todo: "C114 Soil Scientist's optional after-worker exchange is not offered after using Clay Pit; the play returns decision null and no goods change.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C114",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C114", "E2E_SETUP_C114"],
    definitions: {E2E_SETUP_C114: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C114");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C114"),
    quietPick, 400);
  view = await playOccupation(ctx, "C114");
  assert.ok(view.public.players[0].played_cards.includes("C114"));
  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional", "C114 must offer its optional exchange");
  assert.equal(view.decision?.source_card, "C114");
  const after = view.public.players[0].supply;
  assert.equal(after.grain - before.grain, 2, "2 grain are gained");
  assert.deepEqual(errors, []);
});
