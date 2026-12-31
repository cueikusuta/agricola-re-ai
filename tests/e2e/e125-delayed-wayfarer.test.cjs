"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E125 遅れてきた旅人 (Delayed Wayfarer): on play gain 1 building resource
// of choice, then once this round after all people are placed may place one
// person from the supply.
test("E125: the occupation form lets the player choose the building resource", {
  timeout: 300000,
  todo: "Webの授業フォームがE125の建築資材選択(PlayOccupationChoice)を提示せず、PlayOccupation送信が card requires a choice で拒否される",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E125", "E2E_SETUP_E125"],
    definitions: {E2E_SETUP_E125: richOccupation("E2E_SETUP_E125")},
  });
  const {errors} = ctx;
  const view = await openHand(ctx, "E2E_SETUP_E125", "E125");
  const played = await playOccupation(ctx, "E125");
  assert.ok(played.public.players[0].played_cards.includes("E125"));
  assert.deepEqual(errors, []);
});
