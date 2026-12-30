"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C107: Baker presents the on-play Bake Bread action in the Web", {
  timeout: 240000,
  todo: "C107 Baker's on-play Bake Bread action is not presented by the Web; playing it with grain and a fireplace returns decision null, and the feeding editor has no Baker control.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C107",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C107", "E2E_SETUP_C107"],
    definitions: {E2E_SETUP_C107: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C107");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C107"),
    quietPick, 400);
  view = await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "C107"}}});
  assert.ok(view.public.players[0].played_cards.includes("C107"));
  assert.ok(view.decision, "C107 must offer the optional Bake Bread action on play");
  assert.deepEqual(errors, []);
});
