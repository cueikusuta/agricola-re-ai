"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C057: Crudite offers buying 1 vegetable for 3 food when played", {
  timeout: 240000,
  todo: "C057's on-play optional purchase is not presented by the Web; playing it returns decision null and grants no vegetable",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C057", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C057", "E2E_SETUP_C057"],
    definitions: {E2E_SETUP_C057: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C057");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C057");
  assert.ok(view.public.players[0].played_cards.includes("C057"));
  assert.ok(view.decision, "C057 must ask whether to buy 1 vegetable for 3 food");
  assert.deepEqual(errors, []);
});
