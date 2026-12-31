"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D139 議長 (Chairman): when another player uses Meeting Place both that
// player and the owner gain 1 food; the owner's own Meeting Place use grants
// the owner 1 food.
test("D139: using Meeting Place grants the owner 1 food", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D139");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D139", "E2E_SETUP_D139"],
    definitions: {E2E_SETUP_D139: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D139"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D139");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D139") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D139");
  assert.ok(view.public.players[0].played_cards.includes("D139"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  const before = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "meeting_place", detail: "None"});
  assert.equal(view.public.players[0].supply.food - before, 1,
    "the owner gains 1 food for their own Meeting Place use");
  const after = view.public.players[0].supply.food;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D139"));
    assert.equal(loaded.public.players[0].supply.food, after);
  });
  assert.deepEqual(errors, []);
});
