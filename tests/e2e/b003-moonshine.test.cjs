"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

// B003 prints a choice — randomly reveal one occupation from hand, then either
// pay 2 food to play it or give it to the left neighbour. The browser now
// presents the pay-or-pass decision before any food or occupation moves.
test("B003: Moonshine offers paying 2 food to play the random occupation or passing it left", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B003", {food: 2});
  const ctx = await start(t, {cardIds: ["B003", "E2E_SETUP_B003"], definitions: {E2E_SETUP_B003: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B003");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0].supply.food;
  view = await playMinor(ctx, "B003");
  const played = view.public.players[0].played_cards;
  assert.equal(view.decision?.type, "b003_moonshine", "B003 must present the pay-2-food-or-pass decision");
  assert.equal(view.decision.can_pay, true, "2 food covers the printed fee");
  assert.equal(view.public.players[0].supply.food, before, "no food moves before the owner chooses");
  assert.ok(!played.includes(view.decision.occupation), "no occupation is played before the owner chooses");
  const resolved = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    choice: "pay",
  });
  assert.equal(resolved.decision ?? null, null, "the Moonshine choice resolves");
  assert.equal(resolved.public.players[0].supply.food, before - 2, "the 2-food fee is paid");
  assert.ok(resolved.public.players[0].played_cards.includes(view.decision.occupation),
    "the chosen occupation enters the player's played area");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, before - 2);
    assert.ok(loaded.public.players[0].played_cards.includes(view.decision.occupation));
  });
});
