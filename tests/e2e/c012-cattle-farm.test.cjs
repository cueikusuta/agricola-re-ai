"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, emptyCells, playMinor, playOccupation, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const holding = (player, card) =>
  (player.card_animal_holdings ?? []).find(entry => entry.card_id === card);

test("C012: Cattle Farm holds one cattle per pasture on the card", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C012", {food: 30, wood: 12, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C012", "E2E_SETUP_C012"],
    definitions: {E2E_SETUP_C012: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C012");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("fencing") && v.public.players[0].supply.wood >= 5 &&
      emptyCells(v.public.players[0]).length > 0, 600);
  const pastureCell = emptyCells(view.public.players[0])[0];
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[pastureCell]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "one pasture stands on the farm");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 600);
  view = await playMinor(ctx, "C012");
  const played = view.public.players[0];
  assert.ok(played.played_cards.includes("C012"));
  const slot = holding(played, "C012");
  assert.ok(slot, "C012 provides a cattle holding");
  assert.equal(slot.capacity, "per_pasture", "capacity is one cattle per pasture");
  assert.deepEqual(slot.kind, {specific: "cattle"});
  assert.deepEqual(slot.animals, []);

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("cattle_market") &&
      (v.public.animal_accumulations?.cattle_market ?? 0) >= 1, 1600);
  const onMarket = view.public.animal_accumulations.cattle_market;
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "cattle_market",
    detail: {
      Animals: {
        animal: "cattle",
        to_pastures: [],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: onMarket - 1,
        to_cards: [{card_id: "C012", quantity: 1}],
      },
    },
  });
  const after = view.public.players[0];
  assert.deepEqual(holding(after, "C012").animals, ["cattle"], "the cattle lives on the card");
  assert.equal(animalCount(after, "cattle"), animalCount(before, "cattle") + 1);
  await saveReload(ctx, loaded => {
    assert.deepEqual(holding(loaded.public.players[0], "C012").animals, ["cattle"]);
  });
  assert.deepEqual(errors, []);
});
