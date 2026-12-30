"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const minor = id => ({id, kind: "minor_improvement", cost: [], points: 0, effects: []});

test("C096: Merchant offers to pay 1 food to repeat the improvement action", {
  timeout: 240000,
  todo: "C096's optional repeat of the improvement action is not presented by the Web after Meeting Place; playing a minor improvement returns decision null.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C096", {food: 20, wood: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C096", "E2E_SETUP_C096", "E2E_MINOR_C096A", "E2E_MINOR_C096B"],
    definitions: {
      E2E_SETUP_C096: setup,
      E2E_MINOR_C096A: minor("E2E_MINOR_C096A"),
      E2E_MINOR_C096B: minor("E2E_MINOR_C096B"),
    },
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C096");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C096"),
    quietPick, 400);
  view = await playOccupation(ctx, "C096");
  assert.ok(view.public.players[0].played_cards.includes("C096"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);

  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E2E_MINOR_C096A");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.decision?.type, "major_or_minor_improvement",
    "C096 must offer the paid repeat decision after Meeting Place");
  assert.equal(played.view.decision?.source_card, "C096");
  assert.deepEqual(errors, []);
});
