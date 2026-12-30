"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const holding = (player, card) =>
  (player.card_animal_holdings ?? []).find(entry => entry.card_id === card);

test("C011: Wildlife Reserve holds one sheep, boar and cattle on the card", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C011", {food: 30, wood: 6});
  const dummy = {id: "E2E_OCC_C011", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C011", "E2E_SETUP_C011", "E2E_OCC_C011"],
    definitions: {E2E_SETUP_C011: setup, E2E_OCC_C011: dummy},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C011");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "E2E_OCC_C011");
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_C011"));
  assert.ok(view.public.players[0].played_cards.includes("E2E_OCC_C011"),
    "two occupations are in play before C011");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") && view.public.round >= 3, 600);
  view = await playMinor(ctx, "C011");
  const played = view.public.players[0];
  assert.ok(played.played_cards.includes("C011"));
  const slot = holding(played, "C011");
  assert.ok(slot, "C011 provides a card holding");
  assert.equal(slot.capacity, "one_per_species", "the card holds one of each species");
  assert.equal(slot.kind, "mixed");
  assert.deepEqual(slot.animals, [], "the holding starts empty");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("sheep_market") &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1, 1200);
  const sheepOnMarket = view.public.animal_accumulations.sheep_market;
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {
      Animals: {
        animal: "sheep",
        to_pastures: [],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: sheepOnMarket - 1,
        to_cards: [{card_id: "C011", quantity: 1}],
      },
    },
  });
  const after = view.public.players[0];
  assert.deepEqual(holding(after, "C011").animals, ["sheep"], "the sheep lives on the card");
  assert.equal(animalCount(after, "sheep"), animalCount(before, "sheep") + 1);
  await saveReload(ctx, loaded => {
    assert.deepEqual(holding(loaded.public.players[0], "C011").animals, ["sheep"]);
  });
  assert.deepEqual(errors, []);
});
