"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E002 改築資材 (Renovation Materials): minor improvement, cost 3 clay + 1
// reed, prerequisite a wood house. Renovate to a clay house for free, then
// pass the card to the left neighbor's hand.
test("E002: pays 3 clay + 1 reed, renovates a wood house to clay for free, and passes left", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E002", "E2E_SETUP_E002"],
    definitions: {E2E_SETUP_E002: richOccupation("E2E_SETUP_E002")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E002"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E002");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E002"),
    idle, 600);
  const before = view.public.players[0];
  assert.equal(before.house, "wood");
  view = await playMinor(ctx, "E002");
  const after = view.public.players[0];
  assert.equal(after.house, "clay", "the house is renovated to clay");
  assert.equal(after.supply.clay, before.supply.clay - 3, "paid 3 clay");
  assert.equal(after.supply.reed, before.supply.reed - 1, "paid 1 reed");
  assert.equal(after.played_cards.includes("E002"), false, "the card does not stay in front");
  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands[1].filter(id => id === "E002").length, 1,
    "the left neighbor's hand receives E002");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].house, "clay");
    assert.equal(loaded.public.players[0].played_cards.includes("E002"), false);
  });
  assert.deepEqual(errors, []);
});
