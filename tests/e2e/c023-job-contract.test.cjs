"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, saveReload, start,
} = require("./support/verify-batch14.cjs");

test("C023: Job Contract uses Day Laborer and Lessons with one person", {
  timeout: 300000,
}, async t => {
  const dummy = {id: "E2E_OCC_C023", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C023", "E2E_OCC_C023"],
    definitions: {E2E_OCC_C023: dummy},
  });
  const {api, errors, page} = ctx;
  let view = await driveQuiet(ctx, ctx.view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 200);
  view = await playMinor(ctx, "C023");
  assert.ok(view.public.players[0].played_cards.includes("C023"),
    "C023 is playable with no occupation played");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("day_laborer") &&
      (v.public.space_occupants?.lessons ?? 0) === 0 &&
      (v.public.space_occupants?.day_laborer ?? 0) === 0, 400);
  const before = view;
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  await page.locator("#jobContractUse").selectOption("use");
  await page.locator("#jobContractOccupation").selectOption("E2E_OCC_C023");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.equal(view.public.workers_placed[0], before.public.workers_placed[0] + 1,
    "one person covers both spaces");
  assert.equal((view.public.space_occupants?.lessons ?? 0) >= 1, true,
    "the same person also uses the Lessons space");
  assert.equal((view.public.space_occupants?.day_laborer ?? 0) >= 1, true,
    "the Day Laborer space remains occupied");
  assert.ok(view.public.players[0].played_cards.includes("E2E_OCC_C023"),
    "the Lessons step plays an occupation");
  assert.equal(view.public.players[0].supply.food, before.public.players[0].supply.food + 2,
    "the Day Laborer step pays 2 food and the Lessons occupation costs 0");
  await saveReload(ctx, loaded => {
    const after = loaded.public;
    assert.equal(after.workers_placed[0], view.public.workers_placed[0]);
    assert.equal((after.space_occupants?.lessons ?? 0) >= 1, true);
    assert.ok(after.players[0].played_cards.includes("E2E_OCC_C023"));
    assert.equal(after.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
