"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B071: Harvest House gains 1 food, 1 grain and 1 vegetable when harvests equal occupations", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B071", {wood: 1, clay: 1, reed: 1, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B071", "E2E_SETUP_B071"],
    definitions: {E2E_SETUP_B071: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B071");
  view = await driveUntil(api, view,
    v => v.public.round >= 5 && v.legal.includes("meeting_place") &&
      v.public.workers_placed[0] === 0 && !v.harvest, safe, 400);
  const before = view.public.players[0];
  view = await playMinor(ctx, "B071");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("B071"));
  assert.equal(after.supply.food, before.supply.food + 1, "1 food");
  assert.equal(after.supply.grain, before.supply.grain + 1, "1 grain");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "1 vegetable");
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.clay, before.supply.clay - 1, "1 clay cost");
  assert.equal(after.supply.reed, before.supply.reed - 1, "1 reed cost");
  assert.equal(view.standings.scores[0].categories.cards, 2, "printed 2 points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B071"));
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
  });
  assert.deepEqual(errors, []);
});
