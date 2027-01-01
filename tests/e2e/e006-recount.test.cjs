"use strict";

// E006 — 再集計 / Recount (deck E, minor improvement)
//
// Card text: "Of the building resources, gain +1 of each kind you already
// hold 4 or more of; then place this card into the left neighbour's hand
// (not in front of you)."
//
// Verification (normal real play through the Web entry, no artificial effect
// injection of E006 itself): a single mixed-threshold scenario exercises
// both branches of the per-good rule at once —
//   * building resources held >=4  -> gain +1 of that kind;
//   * building resources held <=3  -> gain nothing of that kind;
//   * food / grain                 -> excluded even when held >=4.
// The card leaves P0's hand into the left neighbour's hand (not on the
// board), and the result survives save/reload.
//
// The only crafted piece is a setup occupation that grants starting stock
// through a real card play (the same harness idiom used by a007); E006 is
// always the real registry card played through meeting_place. Because the
// harness advances the game with idle actions that may themselves grant
// resources/food/grain, every assertion is made relative to the supply
// captured immediately before playing E006 (threshold tested per good).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {leftNeighborHand, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");
const {advanceUntil} = require("./support/verify.cjs");

const BUILDING = ["wood", "clay", "reed", "stone"];

function supply(view, seat) {
  return view.public.players[seat].supply;
}

// E006 grants +1 of a good only when the owner already holds >=4 of it.
function expectedDelta(before, good) {
  return before[good] >= 4 ? 1 : 0;
}

test("E006: Recount grants +1 only of building resources held >=4, excludes food/grain, passes left", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_E006", kind: "occupation", cost: [], points: 0,
    effects: [
      // wood/clay seeded at the threshold (>=4 -> +1 branch);
      // reed/stone seeded below it (<=3 -> +0 branch).
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 3}},
      {OnPlayGain: {good: "stone", amount: 3}},
      // food/grain are >=4 too, so they are live exclusion candidates.
      {OnPlayGain: {good: "food", amount: 5}},
      {OnPlayGain: {good: "grain", amount: 5}},
    ],
  };
  const ctx = await start(t, {cardIds: ["E006", "E2E_SETUP_E006"], definitions: {E2E_SETUP_E006: setup}});
  const {page, errors, api} = ctx;

  // Seed P0's stock via a real occupation play, then advance to meeting_place.
  let view = await playOccupation(ctx, "E2E_SETUP_E006");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);

  const before = supply(view, 0);
  // Setup intent: wood/clay at/over the threshold, food/grain over it too.
  assert.ok(before.wood >= 4, `wood seeded >=4 (had ${before.wood})`);
  assert.ok(before.clay >= 4, `clay seeded >=4 (had ${before.clay})`);
  assert.ok(before.food >= 4, `food is a candidate that must be excluded (had ${before.food})`);
  assert.ok(before.grain >= 4, `grain is a candidate that must be excluded (had ${before.grain})`);

  // Play the REAL E006 through the meeting_place action.
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E006");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);

  const after = supply(played.view, 0);
  // Per-good threshold: +1 only for goods already held >=4 (idle gains during
  // advanceUntil may have moved a good across the line; the rule is evaluated
  // on the supply at play time, which is exactly `before`).
  for (const good of BUILDING) {
    const delta = expectedDelta(before, good);
    assert.equal(after[good], before[good] + delta,
      `${good} ${delta === 0 ? "unchanged (held <4)" : "+1 (held >=4)"} (before ${before[good]})`);
  }
  assert.equal(after.food, before.food, "food excluded (not a building resource)");
  assert.equal(after.grain, before.grain, "grain excluded (not a building resource)");

  // Card leaves P0: not on the board, out of the hand, into the left neighbour's hand.
  assert.equal(played.view.public.players[0].played_cards.includes("E006"), false,
    "Recount is not placed in front of the player");
  assert.equal(played.view.hand.includes("E006"), false, "Recount leaves P0's hand");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "E006").length, 1,
    "the left neighbour's hand receives E006");

  await saveReload(ctx, loaded => {
    const reloaded = supply(loaded, 0);
    for (const good of BUILDING) {
      assert.equal(reloaded[good], after[good], `${good} persists after save/reload`);
    }
    assert.equal(reloaded.food, after.food);
    assert.equal(reloaded.grain, after.grain);
    assert.equal(loaded.public.players[0].played_cards.includes("E006"), false,
      "E006 stays out of the board after save/reload");
  });

  assert.deepEqual(errors, []);
});
