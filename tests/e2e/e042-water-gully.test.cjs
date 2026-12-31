"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E042 水路 (Water Gully): minor improvement, cost 1 stone, prerequisite the
// Well major improvement, 0 points. Place 1 cattle, 1 grain and 1 cattle on the
// next 3 round spaces in that order; gain each at the round start.
test("E042: owning the Well schedules cattle, grain, cattle on the next 3 rounds", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E042", "E2E_SETUP_E042"],
    definitions: {E2E_SETUP_E042: richOccupation("E2E_SETUP_E042")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E042"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E042");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("well");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(bought.view.public.players[0].improvements.includes("well"));

  view = await driveUntil(api, bought.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E042"),
    idle, 600);
  const playRound = view.public.round;
  view = await playMinor(ctx, "E042");
  assert.ok(view.public.players[0].played_cards.includes("E042"));
  const save = await readSave(ctx);
  const deliveries = save.game.public.players[0].round_space_deliveries;
  const expected = [
    [playRound + 1, {animal: {animal: "cattle", amount: 1}}],
    [playRound + 2, {good: {good: "grain", amount: 1}}],
    [playRound + 3, {animal: {animal: "cattle", amount: 1}}],
  ];
  assert.deepEqual(Object.keys(deliveries).map(Number), expected.map(([round]) => round),
    "deliveries land on the next 3 round spaces");
  for (const [round, payload] of expected) {
    assert.deepEqual(deliveries[round][0].payload, payload, `round ${round} payload`);
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E042"));
  });
  assert.deepEqual(errors, []);
});
