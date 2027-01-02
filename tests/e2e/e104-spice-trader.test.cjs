"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E104 スパイス商人 (Spice Trader): if played in round 4 or before, place
// 3 vegetables on round space 11; take them at the start of round 11.
test("E104: playing in round 2 delivers 3 vegetables at the start of round 11", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E104", "E2E_SETUP_E104"],
    definitions: {E2E_SETUP_E104: richOccupation("E2E_SETUP_E104")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E104", "E104");
  assert.ok(view.public.round <= 4);
  const vegetablesBefore = view.public.players[0].supply.vegetable;
  view = await playOccupation(ctx, "E104");
  assert.ok(view.public.players[0].played_cards.includes("E104"));
  view = await driveQuiet(api, view, v => v.public.round >= 11 && !v.harvest);
  assert.equal(view.public.round, 11);
  assert.equal(view.public.players[0].supply.vegetable, vegetablesBefore + 3,
    "round space 11 pays out the 3 placed vegetables");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E104"));
    assert.equal(loaded.public.players[0].supply.vegetable, vegetablesBefore + 3);
  });
  assert.deepEqual(errors, []);
});
