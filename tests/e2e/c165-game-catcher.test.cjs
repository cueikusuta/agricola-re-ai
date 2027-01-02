"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C165: Game Catcher pays 1 food per remaining harvest and gains 1 cattle and 1 boar on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C165", {food: 30, wood: 10, reed: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C165", "E2E_SETUP_C165"],
    definitions: {E2E_SETUP_C165: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C165");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 600);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C165"),
    quietPick, 600);
  const round = view.public.round;
  const harvestsLeft = [4, 7, 9, 11, 13, 14].filter(r => r >= round).length;
  const before = view.public.players[0];
  view = await playOccupation(ctx, "C165");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("C165"));
  assert.equal(before.supply.food - after.supply.food, harvestsLeft + 1,
    `food equal to the ${harvestsLeft} remaining harvests is paid, plus the 1-food Lessons fee`);
  assert.equal(animalCount(after, "cattle"), 1, "1 cattle is gained");
  assert.equal(animalCount(after, "boar"), 1, "1 boar is gained");

  await saveReload(ctx, loaded => {
    const saved = loaded.public.players[0];
    assert.ok(saved.played_cards.includes("C165"));
    assert.equal(animalCount(saved, "cattle"), 1);
    assert.equal(animalCount(saved, "boar"), 1);
  });
  assert.deepEqual(errors, []);
});
