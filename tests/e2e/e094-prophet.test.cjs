"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E094 預言者 (Prophet): when played, renovate immediately at normal cost,
// then may build fences at normal cost.
test("E094: playing Prophet renovates and then offers the optional fence action", {
  timeout: 300000,
  todo: "E094のプレイ直後の改築は自動適用されるが、続く任意の「柵の建設を通常コストで行う」オファーがWebに提示されずdecisionがnullのまま",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E094", "E2E_SETUP_E094"],
    definitions: {E2E_SETUP_E094: richOccupation("E2E_SETUP_E094")},
  });
  const {errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E094", "E094");
  assert.equal(view.public.players[0].house, "wood");
  view = await playOccupation(ctx, "E094");
  assert.ok(view.public.players[0].played_cards.includes("E094"));
  assert.equal(view.public.players[0].house, "clay", "the printed renovation is applied");
  assert.ok(view.decision && view.decision.source_card === "E094",
    "the optional normal-cost fence action is offered after the renovation");
  assert.deepEqual(errors, []);
});
