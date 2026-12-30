"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known Web gap: B141 offers optional exchanges (0/1/3 clay for 1/2/3 grain)
// through Detail::PlayOccupationChoice. The lessons form only sends plain
// PlayOccupation, so the exchange is silently declined with decision null.
// The passive "counts as 1 field" half is present (card_fields shows 1).
test("B141: Field Caretaker offers the optional clay-for-grain exchange when played", {
  timeout: 180000,
  todo: "the Web occupation form never sends PlayOccupationChoice for B141; the exchange auto-declines with decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B141", {food: 20, clay: 5});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B141", "E2E_SETUP_B141"],
    definitions: {E2E_SETUP_B141: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B141");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const grainBefore = view.public.players[0].supply.grain;
  const clayBefore = view.public.players[0].supply.clay;
  view = await playOccupation(ctx, "B141");
  assert.ok(view.public.players[0].played_cards.includes("B141"));
  assert.ok(view.decision || view.public.players[0].supply.grain > grainBefore,
    "B141 must offer the clay-for-grain exchange when played");
  assert.ok(view.public.players[0].supply.clay <= clayBefore);
  assert.deepEqual(errors, []);
});
