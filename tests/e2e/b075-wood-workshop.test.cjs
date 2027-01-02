"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B075: Wood Workshop grants 1 wood before a later improvement, enabling a wood-cost play", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B075", {clay: 2, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B075", "B062", "E2E_SETUP_B075"],
    definitions: {E2E_SETUP_B075: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B075");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const beforeWorkshop = view.public.players[0];
  view = await playMinor(ctx, "B075");
  let after = view.public.players[0];
  assert.ok(after.played_cards.includes("B075"));
  assert.equal(after.supply.clay, beforeWorkshop.supply.clay - 1, "1 clay cost");
  assert.equal(after.supply.wood, beforeWorkshop.supply.wood, "no wood is gained by B075's own play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  view = await playMinor(ctx, "B062");
  after = view.public.players[0];
  assert.ok(after.played_cards.includes("B062"), "B062 is played");
  assert.equal(after.supply.wood, before.supply.wood,
    "B075 credits 1 wood before the 1-wood cost so the stock is unchanged");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B062"));
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
