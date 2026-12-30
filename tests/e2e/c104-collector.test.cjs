"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C104: Collector's private action space lets the owner pick distinct goods in the Web", {
  timeout: 240000,
  todo: "C104 Collector's owner-only action space is usable only with the default goods mask; the Web exposes no picker for choosing 6/7/8/9 distinct goods and the detail hints contain no options.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C104",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C104", "E2E_SETUP_C104"],
    definitions: {E2E_SETUP_C104: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C104");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C104"),
    quietPick, 400);
  view = await playOccupation(ctx, "C104");
  assert.ok(view.public.players[0].played_cards.includes("C104"));
  view = await driveUntil(api, view,
    v => v.legal.includes("collector") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const hint = view.detail_hints?.collector;
  assert.ok(Array.isArray(hint?.options) && hint.options.length > 0,
    "the Web must expose the distinct-goods choices for the Collector space: " + JSON.stringify(hint));
  assert.deepEqual(errors, []);
});
