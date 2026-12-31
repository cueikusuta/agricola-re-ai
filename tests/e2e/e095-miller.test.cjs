"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E095 製粉業者 (Miller): when played, may build a baking improvement at
// normal cost; when another player uses Grain Seeds, gain a Bake Bread action.
test("E095: playing Miller offers a baking improvement at normal cost", {
  timeout: 300000,
  todo: "E095のプレイ時の任意「パン焼き進歩を通常コストで建設」がWebに提示されずdecisionがnullのまま",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E095", "E2E_SETUP_E095"],
    definitions: {E2E_SETUP_E095: richOccupation("E2E_SETUP_E095")},
  });
  const {errors} = ctx;
  const view = await openHand(ctx, "E2E_SETUP_E095", "E095");
  const played = await playOccupation(ctx, "E095");
  assert.ok(played.public.players[0].played_cards.includes("E095"));
  assert.ok(played.decision && played.decision.source_card === "E095",
    "the optional baking improvement build is offered on play");
  assert.deepEqual(errors, []);
});
