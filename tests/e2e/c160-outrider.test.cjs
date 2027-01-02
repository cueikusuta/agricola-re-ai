"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C160: Outrider gains 1 grain before using the action space on the newest round card", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C160", {food: 30, wood: 10});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C160", "E2E_SETUP_C160"],
    definitions: {E2E_SETUP_C160: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C160");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C160"),
    quietPick, 600);
  view = await playOccupation(ctx, "C160");
  assert.ok(view.public.players[0].played_cards.includes("C160"));

  const roundSpace = view.public.revealed[view.public.revealed.length - 1];
  view = await driveUntil(api, view,
    v => v.legal.includes(roundSpace) && !v.decision && !v.harvest &&
      v.public.revealed[v.public.revealed.length - 1] === roundSpace,
    quietPick, 600);
  const before = view.public.players[0].supply.grain;
  view = await api("/api/play", {space: roundSpace, detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.players[0].supply.grain - before, 1,
    "1 grain is gained before the current round space is used");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C160"));
    assert.equal(loaded.public.players[0].supply.grain, view.public.players[0].supply.grain);
  });
  assert.deepEqual(errors, []);
});
