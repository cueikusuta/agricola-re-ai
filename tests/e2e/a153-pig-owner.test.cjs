"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, playOccupationWhenReady, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A153: Pig Owner scores 3 bonus points the first time the farm holds 5 boars", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A153", {food: 30, wood: 20});
  const boars = {id: "S_BOAR", kind: "occupation", cost: [], points: 0, effects: [{OnPlayGainAnimal: {animal: "boar", amount: 5}}]};
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A153", "E2E_SETUP_A153", "S_BOAR"],
    definitions: {E2E_SETUP_A153: setup, S_BOAR: boars},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A153");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1], [2], [3]]}}});
  assert.equal(view.public.players[0].pastures.length, 3, "three one-cell pastures were built");

  view = await playOccupationWhenReady(ctx, view, "A153");
  assert.ok(view.public.players[0].played_cards.includes("A153"));
  const beforeCards = view.standings.scores[0].categories.cards;
  view = await playOccupationWhenReady(ctx, view, "S_BOAR");
  const held = view.public.players[0].pastures.reduce((sum, p) => sum + (p.animal === "boar" ? p.quantity : 0), 0);
  assert.equal(held, 5, "the farm holds 5 boars");
  assert.equal(view.standings.scores[0].categories.cards - beforeCards, 3, "5 boars score 3 bonus points");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.cards, view.standings.scores[0].categories.cards);
    assert.ok(loaded.public.players[0].played_cards.includes("A153"));
  });
  assert.deepEqual(errors, []);
});
