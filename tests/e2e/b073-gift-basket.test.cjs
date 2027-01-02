"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B073: Gift Basket with two rooms and three occupations gains 1 vegetable", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B073", {reed: 1, food: 10});
  const second = setupOccupation("E2E_OCC_B073_1", {});
  const third = setupOccupation("E2E_OCC_B073_2", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B073", "E2E_SETUP_B073", "E2E_OCC_B073_1", "E2E_OCC_B073_2"],
    definitions: {E2E_SETUP_B073: setup, E2E_OCC_B073_1: second, E2E_OCC_B073_2: third},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B073");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B073_1", "lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B073_2", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 3, "three occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  const rooms = before.farm.filter(cell => cell.tile === "Room").length;
  assert.equal(rooms, 2, "the starting farm has two rooms");
  view = await playMinor(ctx, "B073");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("B073"));
  assert.equal(after.supply.reed, before.supply.reed - 1, "1 reed cost");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "two rooms gain 1 vegetable");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B073"));
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
  });
  assert.deepEqual(errors, []);
});
