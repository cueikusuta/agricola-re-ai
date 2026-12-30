"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, finishHarvest, playMinor, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D076: Social Benefits grants 1 wood and 1 clay after feeding when the owner has no food", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D076", {reed: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D076", "E2E_SETUP_D076"],
    definitions: {E2E_SETUP_D076: setup},
  });
  const {api, errors} = ctx;
  const choose = filler([
    "lessons", "meeting_place", "fishing", "day_laborer", "resource_market", "sheep_market",
  ]);
  let view = await playOccupation(ctx, "E2E_SETUP_D076");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D076") && !v.decision && !v.harvest,
    choose, 400);
  view = await playMinor(ctx, "D076");
  assert.ok(view.public.players[0].played_cards.includes("D076"));
  let current = view;
  for (let step = 0; step < 600 && !current.harvest; step++) {
    assert.equal(current.decision ?? null, null, "no decision before the round-4 harvest");
    assert.equal(current.public.finished, false, "the game does not finish before round 4");
    assert.ok(current.public.round <= 4, "the first harvest starts in round 4");
    const action = choose(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.harvest, "the round-4 harvest begins");
  const before = current.public.players[0];
  assert.ok(before.supply.food < 4, "stored food is insufficient for the 2-person family");
  view = await finishHarvest(api, current);
  const after = view.public.players[0];
  assert.equal(after.supply.food, 0, "feeding leaves no food");
  assert.equal(after.supply.wood, before.supply.wood + 1,
    "Social Benefits grants 1 wood after feeding with no food");
  assert.equal(after.supply.clay, before.supply.clay + 1,
    "Social Benefits grants 1 clay after feeding with no food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D076"));
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
  });
  assert.deepEqual(errors, []);
});
