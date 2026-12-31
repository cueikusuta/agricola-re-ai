"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// D164 ペット育成人 (Pet Grower): after the owner uses an animal market
// space and keeps no animals at home afterwards, gains 1 sheep.
test("D164: using Sheep Market and ending with an empty home gains 1 sheep", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D164", "E2E_SETUP_D164"],
    definitions: {E2E_SETUP_D164: richSetup("E2E_SETUP_D164")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D164"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D164");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D164") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D164");
  assert.ok(owner(view).played_cards.includes("D164"));

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1,
    idle, 800);
  const pile = view.public.animal_accumulations.sheep_market;
  assert.equal(animalCount(owner(view), "sheep"), 0, "no animals before the market");
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [], to_stables: [], pet: false,
      cook: 0, discard: pile, to_cards: [],
    }},
  });
  assert.equal(animalCount(owner(view), "sheep"), 1,
    "the empty home after the market gains the D164 sheep");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D164"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), 1);
  });
  assert.deepEqual(errors, []);
});
