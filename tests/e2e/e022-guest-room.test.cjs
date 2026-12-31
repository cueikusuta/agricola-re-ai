"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E022 ゲストルーム (Guest Room): on play any number of food is put on the
// card; once per round 1 food from the card places 1 person from the supply.
test("E022: playing the card opens the choose-gain offer for food on the card", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E022", "E2E_SETUP_E022"],
    definitions: {E2E_SETUP_E022: richSetup("E2E_SETUP_E022", {wood: 14, reed: 10})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E022"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E022");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E022") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E022");
  assert.ok(owner(view).played_cards.includes("E022"));
  const decision = view.decision;
  assert.equal(decision?.type, "choose_gain",
    "the on-play food placement offer is presented in the Web");
  const foodBefore = owner(view).supply.food;
  const one = (decision.options || [])
    .findIndex(option => option.good === "food" && option.amount === 1);
  assert.ok(one >= 0, "placing 1 food on the card is offered");
  const resolved = await api("/api/decision", {decision_id: decision.decision_id, gain_index: one});
  assert.equal(owner(resolved).supply.food, foodBefore - 1,
    "the chosen food moves from the supply onto the card");
  assert.notEqual(resolved.decision?.source_card, "E022",
    "the placement offer is settled after choosing an amount");
  assert.deepEqual(errors, []);
});
