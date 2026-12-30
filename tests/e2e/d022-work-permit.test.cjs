"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");

test("D022: Work Permit places a temporary person on round + building materials", {
  timeout: 300000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_D022", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 20}},
      {OnPlayGain: {good: "wood", amount: 3}},
    ],
  };
  const ctx = await start(t, {
    players: 3, cardIds: ["D022", "E2E_SETUP_D022"], definitions: {E2E_SETUP_D022: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D022") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D022");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D022") && !v.decision,
    idle, 300);
  const before = view.public.players[0];
  const materials = before.supply.wood + before.supply.clay + before.supply.reed + before.supply.stone;
  const target = view.public.round + materials;
  assert.ok(target <= 14, "the target round is on the board");
  const played = await playMinor(ctx, "D022");
  const after = played.public.players[0];
  assert.equal(after.supply.food - before.supply.food, -1, "food 1 is paid");
  assert.deepEqual(after.round_space_deliveries[String(target)], [{card_id: "D022", payload: "marker"}],
    "a person marker is placed on the computed future round");
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public.players[0].round_space_deliveries[String(target)],
      [{card_id: "D022", payload: "marker"}]);
  });
  assert.deepEqual(errors, []);
});
