"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, filler, playMinor, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D082: Hunting Trophy is paid with a boar and discounts a House Redevelopment improvement by 1 resource", {
  timeout: 420000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D082", {food: 25, clay: 3, reed: 1}, [
    {OnPlayGainAnimal: {animal: "boar", amount: 1}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D082", "E2E_SETUP_D082"],
    definitions: {E2E_SETUP_D082: setup},
  });
  const {api, errors} = ctx;
  const choose = filler([
    "lessons", "meeting_place", "clay_pit", "resource_market",
    "farmland", "farm_expansion", "fencing", "major_improvement",
    "house_redevelopment", "farm_redevelopment", "western_quarry", "eastern_quarry",
  ]);
  let view = await playOccupation(ctx, "E2E_SETUP_D082");
  const before = view.public.players[0];
  assert.equal(animalCount(before, "boar"), 1, "a boar is available to pay the printed cost");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D082") && !v.decision && !v.harvest,
    choose, 400);
  view = await playMinor(ctx, "D082");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("D082"));
  assert.equal(animalCount(after, "boar"), 0, "1 boar is returned or cooked as the play cost");
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest &&
      v.public.players[0].supply.clay === 3 && v.public.players[0].supply.reed >= 1,
    choose, 900);
  assert.ok(view.legal.includes("house_redevelopment"), "the house-redevelopment space is available");
  const beforeDiscount = view.public.players[0];
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: "fireplace2", instant_bake: 0, pastures: []}},
  });
  const afterDiscount = view.public.players[0];
  assert.ok(afterDiscount.played_cards.includes("D082"));
  assert.equal(afterDiscount.house, "clay");
  assert.ok(afterDiscount.improvements.includes("fireplace2"));
  assert.equal(beforeDiscount.supply.clay - afterDiscount.supply.clay, 3,
    "with D082's 1-resource discount, 3 clay cover the 4-clay renovation-plus-improvement cost");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D082"));
    assert.equal(loaded.public.players[0].supply.clay, afterDiscount.supply.clay);
  });
  assert.deepEqual(errors, []);
});
