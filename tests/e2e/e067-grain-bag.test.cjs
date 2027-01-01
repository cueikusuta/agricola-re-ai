"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E067 穀物袋 (Grain Bag): cost 1 reed, 1 printed point. Each time the owner
// uses Grain Seeds, gain 1 additional grain per baking improvement they own.
test("E067: with the Fireplace, using Grain Seeds gains 1 extra grain", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E067", "E2E_SETUP_E067"],
    definitions: {E2E_SETUP_E067: richOccupation("E2E_SETUP_E067")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E067"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E067");

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(owner(bought.view).improvements.includes("fireplace2"));

  view = await driveUntil(api, bought.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E067"),
    idle, 600);
  const reedBefore = owner(view).supply.reed;
  view = await playMinor(ctx, "E067");
  assert.ok(owner(view).played_cards.includes("E067"));
  assert.equal(owner(view).supply.reed, reedBefore - 1, "pays 1 reed");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const grainBefore = owner(view).supply.grain;
  await ctx.reload();
  await ctx.openSpace("grain_seeds");
  const acted = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(acted.ok, true, acted.text);
  assert.equal(owner(acted.view).supply.grain, grainBefore + 2,
    "1 base grain plus 1 extra grain for the Fireplace");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E067"));
  });
  assert.deepEqual(errors, []);
});
