"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const NON_FOOD_SPACES = [
  "meeting_place", "forest", "clay_pit", "reed_bank", "grove", "hollow", "resource_market",
];

function nonFoodPick(view) {
  const space = NON_FOOD_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C157: Resource Analyzer gains 1 food at round start when ahead in 2+ building materials", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C157", {food: 20, wood: 5, clay: 5, reed: 5, stone: 5});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C157", "E2E_SETUP_C157"],
    definitions: {E2E_SETUP_C157: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C157");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C157"),
    nonFoodPick, 600);
  view = await playOccupation(ctx, "C157");
  assert.ok(view.public.players[0].played_cards.includes("C157"));
  const round = view.public.round;
  const food = view.public.players[0].supply.food;
  const ahead = ["wood", "clay", "reed", "stone"].filter(good =>
    view.public.players.slice(1).every(other => other.supply[good] < view.public.players[0].supply[good]));
  assert.ok(ahead.length >= 2, "the owner leads in at least two building materials");

  view = await driveUntil(api, view,
    v => v.public.round > round && !v.decision && !v.harvest, nonFoodPick, 600);
  assert.equal(view.public.players[0].supply.food, food + 1,
    "the next round start grants 1 food while the owner stays ahead");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C157"));
    assert.equal(loaded.public.players[0].supply.food, food + 1);
  });
  assert.deepEqual(errors, []);
});
