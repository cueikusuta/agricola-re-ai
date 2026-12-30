"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A165: Pig Breeder grants 1 boar on play and breeds the boars for free at the end of round 12", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A165", {food: 20, wood: 16, reed: 4});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A165", "E2E_SETUP_A165"],
    definitions: {E2E_SETUP_A165: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A165");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "A165", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A165"));
  assert.equal(view.public.players[0].pastures[0].animal, "boar");
  assert.equal(view.public.players[0].pastures[0].quantity, 1, "1 boar on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") && (v.public.animal_accumulations?.pig_market ?? 0) >= 1 &&
      v.public.workers_placed[0] === 0, safe);
  const pile = view.public.animal_accumulations.pig_market;
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {animal: "boar", to_pastures: [[0, pile]], to_stables: [], pet: false, cook: 0, discard: 0, to_cards: []}},
  });
  assert.equal(view.public.players[0].pastures[0].quantity, 1 + pile, "the market boars join the first boar");
  assert.ok(view.public.players[0].pastures[0].quantity >= 2, "at least two boars before round 12");

  view = await driveUntil(api, view, v => v.public.round >= 13 || v.public.finished, safe);
  assert.ok(view.public.round >= 13, "round 12 is over");
  assert.equal(view.public.players[0].pastures[0].quantity, 2 + pile,
    "the end-of-round-12 free breeding adds one boar because there is room");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A165"));
    assert.equal(loaded.public.players[0].pastures[0].quantity, 2 + pile);
  });
  assert.deepEqual(errors, []);
});
