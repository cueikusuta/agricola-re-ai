"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("B167: Stable Sergeant offers paying 2 food for 1 sheep, 1 boar and 1 cattle on play", {
  timeout: 300000,
  todo: "B167's on-play optional exchange is not presented by the Web; playing it with room for all three animals returns decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B167", {food: 20, wood: 12});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B167", "E2E_SETUP_B167"],
    definitions: {E2E_SETUP_B167: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B167");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a two-cell pasture was built");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("B167"),
    quietPick, 400);
  view = await playOccupation(ctx, "B167");
  assert.ok(view.public.players[0].played_cards.includes("B167"));
  assert.ok(view.decision, "B167 must ask whether to pay 2 food for 1 sheep, 1 boar and 1 cattle");
  assert.deepEqual(errors, []);
});
