"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];
const SHEEP_OCC = {
  id: "E2E_SHEEP_E021", kind: "occupation", cost: [], points: 0,
  effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 4}}],
};

// E021 羊皮の絨毯 (Sheepskin Carpet): cost 1 sheep, needs 4 sheep; its
// passive lets the owner use the Wish for Children space even when another
// player already occupies it.
test("E021: with 4 sheep the card is bought for 1 sheep through the Web UI", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E021", "E2E_SETUP_E021", "E2E_SHEEP_E021"],
    definitions: {
      E2E_SETUP_E021: richSetup("E2E_SETUP_E021", {wood: 24}),
      E2E_SHEEP_E021: SHEEP_OCC,
    },
  });
  const {api, errors} = ctx;
  const ready = v => v.legal.includes("lessons") && v.public.active_player === 0 &&
    v.public.workers_placed[0] === 0 && !v.decision && !v.harvest;
  let view = await driveUntil(api, ctx.view,
    v => ready(v) && v.hand.includes("E2E_SETUP_E021"), idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E021");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  view = await driveUntil(api, view,
    v => ready(v) && v.hand.includes("E2E_SHEEP_E021"), idle, 800);
  view = await playOccupation(ctx, "E2E_SHEEP_E021");
  assert.equal(animalCount(owner(view), "sheep"), 4, "four sheep allow E021");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E021") && !v.decision && !v.harvest,
    idle, 800);
  view = await playMinor(ctx, "E021");
  assert.ok(owner(view).played_cards.includes("E021"));
  assert.equal(animalCount(owner(view), "sheep"), 3,
    "the printed cost pays exactly 1 sheep");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E021"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), 3);
  });
  assert.deepEqual(errors, []);
});
