"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D152 パトロン (Patron): immediately before playing an occupation after
// D152, gain 2 food. The normal Lessons fee (1 food once an occupation is in
// play) still applies, so the net change is +1 food.
test("D152: a later occupation play grants 2 food before its cost", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D152");
  const later = {id: "E2E_LATER_D152", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D152", "E2E_SETUP_D152", "E2E_LATER_D152"],
    definitions: {E2E_SETUP_D152: setup, E2E_LATER_D152: later},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D152"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D152");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D152") && v.hand.includes("E2E_LATER_D152") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D152");
  assert.ok(view.public.players[0].played_cards.includes("D152"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("E2E_LATER_D152") && !v.decision && !v.harvest,
    idle, 600);
  const before = view.public.players[0].supply.food;
  view = await playOccupation(ctx, "E2E_LATER_D152");
  assert.ok(view.public.players[0].played_cards.includes("E2E_LATER_D152"));
  assert.equal(view.public.players[0].supply.food - before, 1,
    "2 food is gained before the 1-food Lessons fee, for a net +1");
  const after = view.public.players[0].supply.food;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D152"));
    assert.equal(loaded.public.players[0].supply.food, after);
  });
  assert.deepEqual(errors, []);
});
