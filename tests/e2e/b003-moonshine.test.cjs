"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {playMinor, start} = require("./support/verify-b-batch.cjs");

// Known gap: B003 prints a choice — randomly reveal one occupation from hand,
// then either pay 2 food to play it or give it to the left neighbour. In the
// browser the card auto-pays 2 food and plays a random occupation with no
// decision prompt (`decision: null`), so the decline/give-left path is absent.
// Enable once the pay-or-pass decision is presented.
test("B003: Moonshine offers paying 2 food to play the random occupation or passing it left", {
  timeout: 150000,
  skip: "B003 auto-pays 2 food and plays a random occupation with no pay-or-pass choice; reproduction in the PR body",
}, async t => {
  const ctx = await start(t, {cardIds: ["B003"]});
  const before = ctx.view.public.players[0].supply.food;
  const view = await playMinor(ctx, "B003");
  const played = view.public.players[0].played_cards;
  assert.ok(view.decision, "B003 must present the pay-2-food-or-pass decision");
  assert.equal(view.public.players[0].supply.food, before, "no food moves before the owner chooses");
  assert.equal(played.length, 0, "no occupation is played before the owner chooses");
});
