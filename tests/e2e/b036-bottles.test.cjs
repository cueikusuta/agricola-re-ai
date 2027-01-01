"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B036: Bottles charges 1 clay and 1 food per family member and scores 4 points", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B036", {clay: 6, food: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B036", "E2E_SETUP_B036"],
    definitions: {E2E_SETUP_B036: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B036");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const supply = view.public.players[0].supply;
  const family = view.public.players[0].family;
  assert.equal(family, 2, "two family members pay");
  view = await playMinor(ctx, "B036");
  assert.ok(view.public.players[0].played_cards.includes("B036"));
  assert.equal(view.public.players[0].supply.clay, supply.clay - family, "clay paid per family member");
  assert.equal(view.public.players[0].supply.food, supply.food - family, "food paid per family member");
  assert.equal(view.standings.scores[0].categories.cards, 4, "printed 4 points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B036"));
    assert.equal(loaded.standings.scores[0].categories.cards, 4);
  });
  assert.deepEqual(errors, []);
});
