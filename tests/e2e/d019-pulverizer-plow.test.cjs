"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D019: Pulverizer Plow offers an optional pay-1-clay plow after using the clay pit", {
  timeout: 300000,
  todo: "粘土坑の使用後の D019 任意選択（粘土1を払って畑1を耕す）が Web に提示されない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D019");
  const ctx = await start(t, {players: 2, cardIds: ["D019", "E2E_SETUP_D019"], definitions: {E2E_SETUP_D019: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D019") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D019");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D019") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D019");
  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  assert.equal(view.decision?.source_card, "D019", "the optional clay-pit plow offer is presented");
  assert.deepEqual(errors, []);
});
