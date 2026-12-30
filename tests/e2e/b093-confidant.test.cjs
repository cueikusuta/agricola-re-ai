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
    let arrived = played.view;
    for (let step = 0; step < 40 && !arrived.decision && !arrived.harvest; step += 1) {
      const action = safe(arrived);
      assert.ok(action, "an ordinary action is available while waiting for round 2");
      arrived = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    }
    assert.equal(arrived.decision?.type, "b093_round_action",
      "the reserved B093 food and Sow/Fence choice arrive at round 2 start");
    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "b093_round_action" && !busy);
    assert.equal(await page.locator("#b093SowDecision").isVisible(), true);
    assert.equal(await page.locator("#b093FenceDecision").isVisible(), true);
    const declined = await ctx.uiPost("/api/decision", () => page.locator("#b093Decline").click());
    assert.equal(declined.ok, true, declined.text);
    assert.equal(declined.view.decision, null, "declining consumes the round-2 B093 delivery");
  }
  assert.deepEqual(errors, []);
});
