"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B037: Grange needs 6 fields and every animal type, then scores 3 points and 1 food", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B037", {wood: 20, food: 10, reed: 6}, [
    {OnPlayPlowField: {fields: 6, adjacent: false, vegetable_only: false}},
  ]);
  const animals = {
    id: "E2E_ANIM_B037", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGainAnimal: {animal: "sheep", amount: 1}},
      {OnPlayGainAnimal: {animal: "boar", amount: 1}},
      {OnPlayGainAnimal: {animal: "cattle", amount: 1}},
    ],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B037", "E2E_SETUP_B037", "E2E_ANIM_B037"],
    definitions: {E2E_SETUP_B037: setup, E2E_ANIM_B037: animals},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B037");
  const fields = view.public.players[0].farm.filter(cell => typeof cell.tile === "object" && cell.tile.Field).length;
  assert.equal(fields, 6, "six fields are plowed");

  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[11], [12], [13]]}}});
  assert.equal(view.public.players[0].pastures.length, 3, "three separate one-cell pastures");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_ANIM_B037", "lessons");
  assert.deepEqual(view.public.players[0].pastures.map(p => p.animal), ["sheep", "boar", "cattle"]);

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const food = view.public.players[0].supply.food;
  view = await playMinor(ctx, "B037");
  assert.ok(view.public.players[0].played_cards.includes("B037"));
  assert.equal(view.public.players[0].supply.food, food + 1, "on play gains 1 food");
  assert.equal(view.standings.scores[0].categories.cards, 3, "printed 3 points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B037"));
    assert.equal(loaded.public.players[0].supply.food, food + 1);
  });
  assert.deepEqual(errors, []);
});
