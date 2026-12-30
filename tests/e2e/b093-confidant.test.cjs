"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B093 requires choosing 2/3/4 consecutive future round spaces
// when played (Detail::PlayOccupationWithRoundSpaces). The occupation form in
// web/index.html only builds that detail for A089 and sends a plain
// PlayOccupation for B093, which the server rejects with
// "round-space placement requires an explicit play-time selection".
test("B093: Confidant can be played from the browser by choosing 2-4 future round spaces", {
  timeout: 180000,
  todo: "the Web occupation form has no B093 round selector; the server rejects the plain play with 400",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B093", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B093", "E2E_SETUP_B093"],
    definitions: {E2E_SETUP_B093: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B093");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const foodBefore = view.public.players[0].supply.food;

  await page.reload();
  await page.waitForFunction(() => state !== null && !busy);
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("B093");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true,
    "playing B093 from the browser must succeed and reserve food on chosen rounds");
  if (played.ok) {
    assert.ok(played.view.public.players[0].played_cards.includes("B093"));
    assert.ok(played.view.public.players[0].supply.food <= foodBefore - 2,
      "2-4 food are reserved from stock");
  }
  assert.deepEqual(errors, []);
});
