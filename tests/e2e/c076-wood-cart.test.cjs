"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

async function playOccupationAt(ctx, api, view, id) {
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes(id),
    quietPick, 400);
  return playOccupation(ctx, id);
}

test("C076: Wood Cart adds 2 wood whenever the owner uses a wood accumulation space", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C076", {food: 20, wood: 12});
  const fill1 = setupOccupation("E2E_FILL_A_C076", {});
  const fill2 = setupOccupation("E2E_FILL_B_C076", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C076", "E2E_SETUP_C076", "E2E_FILL_A_C076", "E2E_FILL_B_C076"],
    definitions: {E2E_SETUP_C076: setup, E2E_FILL_A_C076: fill1, E2E_FILL_B_C076: fill2},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C076");
  view = await playOccupationAt(ctx, api, view, "E2E_FILL_A_C076");
  view = await playOccupationAt(ctx, api, view, "E2E_FILL_B_C076");
  assert.equal(view.public.players[0].played_cards.length >= 3, true, "three occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C076");
  assert.ok(view.public.players[0].played_cards.includes("C076"));

  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const accum = view.public.accumulations?.forest ?? 0;
  const woodBefore = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.equal(view.public.players[0].supply.wood, woodBefore + Math.max(accum, 1) + 2,
    "C076 adds 2 wood on top of the forest accumulation");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C076"));
  });
  assert.deepEqual(errors, []);
});
