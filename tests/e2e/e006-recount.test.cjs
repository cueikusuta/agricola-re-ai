"use strict";

// E006 — 再集計 / Recount (deck E, minor improvement)
//
// Card text: "Of the building resources, gain +1 of each kind you already
// hold 4 or more of; then place this card into the left neighbour's hand
// (not in front of you)."
//
// Verification (normal real play through the Web entry, no artificial effect
// injection of E006 itself):
//   1. Normal: P0 holds >=4 of each building resource (wood/clay/reed/stone)
//      -> gains +1 of each; food/grain are excluded even when >=4.
//   2. Below threshold: P0 holds <=3 of each building resource
//      -> gains nothing, but the card still passes left.
//   3. The card leaves P0's hand into the left neighbour's hand (not on the
//      board), and survives save/reload.
//
// The only crafted piece is a setup occupation that grants starting stock
// through a real card play (the same harness idiom used by a007); E006 is
// always the real registry card played through meeting_place.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {leftNeighborHand, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");
const {advanceUntil} = require("./support/verify.cjs");

function buildingResources(view, seat) {
  const supply = view.public.players[seat].supply;
  return {
    wood: supply.wood,
    clay: supply.clay,
    reed: supply.reed,
    stone: supply.stone,
    food: supply.food,
    grain: supply.grain,
  };
}

test("E006: Recount grants +1 of each building resource held >=4, excludes food/grain, passes left", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_E006", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 5}},
      {OnPlayGain: {good: "grain", amount: 5}},
    ],
  };
  const ctx = await start(t, {cardIds: ["E006", "E2E_SETUP_E006"], definitions: {E2E_SETUP_E006: setup}});
  const {page, errors, api} = ctx;

  // Seed P0's stock to the threshold via a real occupation play.
  let view = await playOccupation(ctx, "E2E_SETUP_E006");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);

  const before = buildingResources(view, 0);
  assert.equal(before.wood, 4, "setup grants 4 wood");
  assert.equal(before.clay, 4, "setup grants 4 clay");
  assert.equal(before.reed, 4, "setup grants 4 reed");
  assert.equal(before.stone, 4, "setup grants 4 stone");
  assert.equal(before.food, 5, "setup grants 5 food (>=4, must be excluded)");
  assert.equal(before.grain, 5, "setup grants 5 grain (>=4, must be excluded)");

  // Play the REAL E006 through the meeting_place action.
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E006");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);

  const after = buildingResources(played.view, 0);
  assert.equal(after.wood, before.wood + 1, "wood +1 (held >=4)");
  assert.equal(after.clay, before.clay + 1, "clay +1 (held >=4)");
  assert.equal(after.reed, before.reed + 1, "reed +1 (held >=4)");
  assert.equal(after.stone, before.stone + 1, "stone +1 (held >=4)");
  assert.equal(after.food, before.food, "food excluded (not a building resource)");
  assert.equal(after.grain, before.grain, "grain excluded (not a building resource)");

  // Card leaves P0: not on the board, into the left neighbour's hand.
  assert.equal(played.view.public.players[0].played_cards.includes("E006"), false,
    "Recount is not placed in front of the player");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "E006").length, 1,
    "the left neighbour's hand receives E006");

  await saveReload(ctx, loaded => {
    const reloaded = buildingResources(loaded, 0);
    assert.equal(reloaded.wood, after.wood);
    assert.equal(reloaded.clay, after.clay);
    assert.equal(reloaded.reed, after.reed);
    assert.equal(reloaded.stone, after.stone);
    assert.equal(reloaded.food, after.food);
    assert.equal(reloaded.grain, after.grain);
    assert.equal(loaded.public.players[0].played_cards.includes("E006"), false,
      "E006 stays out of the board after save/reload");
  });

  assert.deepEqual(errors, []);
});

test("E006: Recount grants nothing when all building resources <=3, still passes left", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_E006", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 3}},
      {OnPlayGain: {good: "clay", amount: 3}},
      {OnPlayGain: {good: "reed", amount: 3}},
      {OnPlayGain: {good: "stone", amount: 3}},
    ],
  };
  const ctx = await start(t, {cardIds: ["E006", "E2E_SETUP_E006"], definitions: {E2E_SETUP_E006: setup}});
  const {page, errors, api} = ctx;

  let view = await playOccupation(ctx, "E2E_SETUP_E006");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);

  const before = buildingResources(view, 0);
  assert.equal(before.wood, 3, "setup grants 3 wood (<4)");
  assert.equal(before.clay, 3, "setup grants 3 clay (<4)");
  assert.equal(before.reed, 3, "setup grants 3 reed (<4)");
  assert.equal(before.stone, 3, "setup grants 3 stone (<4)");

  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E006");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);

  const after = buildingResources(played.view, 0);
  assert.equal(after.wood, before.wood, "wood unchanged (held <4)");
  assert.equal(after.clay, before.clay, "clay unchanged (held <4)");
  assert.equal(after.reed, before.reed, "reed unchanged (held <4)");
  assert.equal(after.stone, before.stone, "stone unchanged (held <4)");

  assert.equal(played.view.public.players[0].played_cards.includes("E006"), false,
    "Recount still leaves the player's board");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "E006").length, 1,
    "the left neighbour's hand still receives E006 below threshold");

  assert.deepEqual(errors, []);
});
