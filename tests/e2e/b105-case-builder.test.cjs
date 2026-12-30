"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B105: Case Builder gains 1 of every food/grain/vegetable/reed/wood already held at 2 or more", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B105", {food: 4, grain: 2, vegetable: 2, reed: 3, wood: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B105", "E2E_SETUP_B105"],
    definitions: {E2E_SETUP_B105: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B105");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const before = {...view.public.players[0].supply};
  for (const good of ["food", "grain", "vegetable", "reed", "wood"]) {
    assert.ok(before[good] >= 2, `${good} starts at 2 or more (${before[good]})`);
  }
  view = await playOccupation(ctx, "B105");
  assert.ok(view.public.players[0].played_cards.includes("B105"));
  const after = view.public.players[0].supply;
  for (const good of ["grain", "vegetable", "reed", "wood"]) {
    assert.equal(after[good], before[good] + 1, `${good} +1`);
  }
  assert.equal(after.food, before.food, "Lessons charges 1 food, offset by B105's +1 food");
  assert.equal(after.clay, before.clay, "clay is not part of the effect");
  assert.equal(after.stone, before.stone, "stone is not part of the effect");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B105"));
    assert.deepEqual(loaded.public.players[0].supply, after);
  });
  assert.deepEqual(errors, []);
});
