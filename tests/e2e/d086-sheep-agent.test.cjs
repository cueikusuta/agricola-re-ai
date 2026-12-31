"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, filler, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

const holding = (player, card) =>
  (player.card_animal_holdings ?? []).find(entry => entry.card_id === card);

test("D086: Sheep Agent lets each animal-free occupation hold 1 sheep", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D086");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D086", "E2E_SETUP_D086"],
    definitions: {E2E_SETUP_D086: setup},
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D086");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D086") && !v.decision && !v.harvest,
    choose, 600);
  view = await playOccupation(ctx, "D086");
  assert.ok(view.public.players[0].played_cards.includes("D086"));
  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("sheep_market") &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1,
    choose, 800);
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
        to_cards: [{card_id: "D086", quantity: 1}],
      },
    },
  });
  const after = view.public.players[0];
  assert.ok(holding(after, "D086"), "D086 provides a card animal holding");
  assert.deepEqual(holding(after, "D086").animals, ["sheep"], "the sheep is stored on D086");
  assert.equal(animalCount(after, "sheep"), animalCount(before, "sheep") + 1);
  await saveReload(ctx, loaded => {
    assert.deepEqual(holding(loaded.public.players[0], "D086").animals, ["sheep"]);
  });
  assert.deepEqual(errors, []);
});
