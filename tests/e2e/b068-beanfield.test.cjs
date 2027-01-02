"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B068: Beanfield turns into one vegetable-only field and scores 1 point", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B068", {food: 6});
  const second = setupOccupation("E2E_OCC_B068", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B068", "E2E_SETUP_B068", "E2E_OCC_B068"],
    definitions: {E2E_SETUP_B068: setup, E2E_OCC_B068: second},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B068");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B068", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 2, "two occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  view = await playMinor(ctx, "B068");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("B068"));
  assert.equal(after.supply.food, before.supply.food - 1, "1 food cost");
  assert.equal(after.farm.filter(cell => typeof cell.tile === "object" && cell.tile.Field).length, 1,
    "one field is plowed");
  assert.equal(after.vegetable_only_fields.length, 1, "the plowed field is vegetable-only");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B068"));
    assert.deepEqual(loaded.public.players[0].vegetable_only_fields,
      after.vegetable_only_fields, "the vegetable-only flag survives save and reload");
  });
  assert.deepEqual(errors, []);
});
