"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, saveReload, start,
} = require("./support/verify-batch17.cjs");

const sown = p => p.farm.filter(c => c.tile && c.tile.Field && c.tile.Field.crop).length;

test("D008: Fern Seeds gains 2 food and 1 grain, sows the grain and passes left", {
  timeout: 300000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_D008", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 10}},
      {OnPlayGain: {good: "grain", amount: 3}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: 2}},
    ],
  };
  const ctx = await start(t, {
    players: 2, cardIds: ["D008", "E2E_SETUP_D008"], definitions: {E2E_SETUP_D008: setup},
  });
  const {api, errors} = ctx;
  let view = await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "E2E_SETUP_D008"}}});
  assert.equal(sown(view.public.players[0]), 2, "the setup sows two grain fields");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D008") && !v.decision,
    idle, 300);
  const before = view.public.players[0];
  const played = await playMinor(ctx, "D008");
  const after = played.public.players[0];
  assert.equal(after.supply.food - before.supply.food, 2, "food 2 is gained");
  assert.equal(sown(after), sown(before) + 1, "the gained grain is immediately sown");
  assert.equal(after.played_cards.includes("D008"), false, "the card is not kept in front of the owner");
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  assert.ok(game.cards.hands[1].includes("D008"), "the card passes to the left neighbour's hand");
  await saveReload(ctx, loaded => {
    assert.equal(sown(loaded.public.players[0]), sown(after));
  });
  assert.deepEqual(errors, []);
});
