"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A144: Sequestrator places 3 reed and 4 clay on the card and pays the first player to reach 3 pastures", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A144", {food: 30, wood: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A144", "E2E_SETUP_A144"],
    definitions: {E2E_SETUP_A144: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A144");
  view = await playOccupation(ctx, "A144", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A144"));
  assert.deepEqual(view.public.card_accumulations["0"].A144, {clay: 4, reed: 3},
    "3 reed and 4 clay are deposited on A144");

  view = await driveUntil(api, view, v => v.legal.includes("fencing"), safe);
  const beforeReed = view.public.players[0].supply.reed;
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1], [2], [3]]}}});
  assert.equal(view.public.players[0].pastures.length, 3, "three pastures were built");
  assert.equal(view.public.players[0].supply.reed - beforeReed, 3, "reaching 3 pastures pays the 3 reed deposit");
  assert.deepEqual(view.public.card_accumulations["0"].A144, {clay: 4},
    "the clay deposit stays on the card until a player reaches 5 fields");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A144"));
    assert.equal(loaded.public.players[0].supply.reed, view.public.players[0].supply.reed);
    assert.deepEqual(loaded.public.card_accumulations["0"].A144, {clay: 4});
  });
  assert.deepEqual(errors, []);
});
