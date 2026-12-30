"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

test("B084: Acorns Basket places 1 boar on the next two round spaces and delivers each at round start", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B084", {wood: 10, food: 20, reed: 2});
  const second = setupOccupation("E2E_OCC_B084_1", {});
  const third = setupOccupation("E2E_OCC_B084_2", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B084", "E2E_SETUP_B084", "E2E_OCC_B084_1", "E2E_OCC_B084_2"],
    definitions: {E2E_SETUP_B084: setup, E2E_OCC_B084_1: second, E2E_OCC_B084_2: third},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B084");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[12]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a pasture is ready for the boars");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B084_1", "lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B084_2", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 3, "three occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playRound = view.public.round;
  const boarsBefore = animalCount(view.public.players[0], "boar");
  view = await playMinor(ctx, "B084");
  assert.ok(view.public.players[0].played_cards.includes("B084"));

  const game = await readGame(ctx);
  const deliveries = game.public.players[0].round_space_deliveries ?? {};
  const expected = [playRound + 1, playRound + 2].map(String);
  for (const key of expected) {
    const entry = (deliveries[key] ?? []).find(item => item.card_id === "B084");
    assert.ok(entry, `round ${key} holds the B084 boar`);
    assert.deepEqual(entry.payload, {animal: {animal: "boar", amount: 1}});
  }

  view = await driveUntil(api, view, v => v.public.round >= playRound + 1 && !v.decision, safe, 400);
  assert.equal(animalCount(view.public.players[0], "boar"), boarsBefore + 1,
    "the first boar is delivered at the next round start");
  view = await driveUntil(api, view, v => v.public.round >= playRound + 2 && !v.decision, safe, 400);
  assert.equal(animalCount(view.public.players[0], "boar"), boarsBefore + 2,
    "the second boar is delivered at the following round start");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B084"));
    assert.equal(animalCount(loaded.public.players[0], "boar"), boarsBefore + 2);
  });
  assert.deepEqual(errors, []);
});
