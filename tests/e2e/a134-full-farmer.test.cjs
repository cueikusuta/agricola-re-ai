"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A134: Full Farmer gains wood+clay on play and scores 1 point per pasture filled to capacity", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A134", {food: 30, wood: 20, reed: 10, clay: 10});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A134", "E2E_SETUP_A134"],
    definitions: {E2E_SETUP_A134: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A134");
  const beforePlay = view.public.players[0].supply;
  view = await playOccupation(ctx, "A134", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A134"));
  assert.equal(view.public.players[0].supply.wood, beforePlay.wood + 1, "on play gains 1 wood");
  assert.equal(view.public.players[0].supply.clay, beforePlay.clay + 1, "on play gains 1 clay");

  view = await driveUntil(api, view, v => v.legal.includes("fencing"), safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a one-cell pasture was built");

  view = await driveUntil(api, view, v => v.legal.includes("sheep_market") &&
    (v.public.animal_accumulations?.sheep_market ?? 0) >= 2, safe);
  const sheep = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {animal: "sheep", to_pastures: [[0, 2]], to_stables: [], pet: false, cook: 0, discard: sheep - 2, to_cards: []}},
  });
  assert.equal(view.public.players[0].pastures[0].quantity, 2, "the one-cell pasture holds 2 sheep");
  assert.equal(view.standings.scores[0].categories.card_bonus, 1, "one full pasture scores 1 point");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pastures[0].quantity, 2);
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
    assert.ok(loaded.public.players[0].played_cards.includes("A134"));
  });
  assert.deepEqual(errors, []);
});
