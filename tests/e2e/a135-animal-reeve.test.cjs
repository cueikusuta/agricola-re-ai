"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, playOccupationWhenReady, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const ANIMAL_SETUP = {
  S_SHEEP: {id: "S_SHEEP", kind: "occupation", cost: [], points: 0, effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 2}}]},
  S_BOAR: {id: "S_BOAR", kind: "occupation", cost: [], points: 0, effects: [{OnPlayGainAnimal: {animal: "boar", amount: 2}}]},
  S_CATTLE: {id: "S_CATTLE", kind: "occupation", cost: [], points: 0, effects: [{OnPlayGainAnimal: {animal: "cattle", amount: 2}}]},
};

test("A135: Animal Reeve grants wood for exact remaining rounds and scores all-animal thresholds", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A135", {food: 30, wood: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A135", "E2E_SETUP_A135", "S_SHEEP", "S_BOAR", "S_CATTLE"],
    definitions: {...ANIMAL_SETUP, E2E_SETUP_A135: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A135");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1], [2], [3]]}}});
  assert.equal(view.public.players[0].pastures.length, 3, "three one-cell pastures were built");

  view = await playOccupationWhenReady(ctx, view, "S_SHEEP");
  view = await playOccupationWhenReady(ctx, view, "S_BOAR");
  view = await playOccupationWhenReady(ctx, view, "S_CATTLE");
  const pastures = view.public.players[0].pastures.map(p => [p.animal, p.quantity]);
  assert.deepEqual(pastures, [["sheep", 2], ["boar", 2], ["cattle", 2]], "2 of each animal are held");
  assert.equal(view.standings.scores[0].categories.card_bonus, 0, "no bonus before Animal Reeve is played");

  view = await driveUntil(api, view, v => v.public.round >= 9 &&
    (v.legal.includes("lessons") || v.legal.includes("extra_lessons")) && !v.harvest, safe);
  assert.equal(view.public.round, 9, "Animal Reeve is played in round 9");
  const space = ["lessons", "extra_lessons"].find(id => view.legal.includes(id));
  const beforeWood = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "A135", space);
  assert.ok(view.public.players[0].played_cards.includes("A135"));
  assert.equal(view.public.players[0].supply.wood - beforeWood, 3, "round 9 (6 remaining rounds) grants 3 wood");
  assert.equal(view.standings.scores[0].categories.card_bonus, 1, "2 of each animal scores 1 all-player bonus");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A135"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
    assert.deepEqual(loaded.public.players[0].pastures.map(p => [p.animal, p.quantity]),
      [["sheep", 2], ["boar", 2], ["cattle", 2]]);
  });
  assert.deepEqual(errors, []);
});
