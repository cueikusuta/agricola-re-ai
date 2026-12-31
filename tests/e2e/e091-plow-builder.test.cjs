"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, idle, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E091 畑作り (Plow Builder): Joinery may be built as a minor improvement;
// during harvest when Joinery is used, may pay 1 food to plow 1 field.
test("E091: the harvest feeding form offers the 1-food plow when Joinery is used", {
  timeout: 300000,
  todo: "E091の収穫給餌フォームに家具製作所使用時の任意「食料1で畑1を耕す」(e091_plow)選択がなく、Webから送れない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E091", "E2E_SETUP_E091"],
    definitions: {E2E_SETUP_E091: richOccupation("E2E_SETUP_E091")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E091", "E091");
  view = await playOccupation(ctx, "E091");
  assert.ok(view.public.players[0].played_cards.includes("E091"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  view = await api("/api/play", {
    space: "meeting_place",
    detail: {Buy: {improvement: "joinery", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("joinery"),
    "E091 allows Joinery through the minor improvement action");
  view = await driveQuiet(api, view, v => !!v.harvest);
  assert.equal(view.harvest.phase, "feeding");
  await ctx.page.reload();
  await ctx.page.waitForFunction(() => !!state && !busy);
  const hint = await ctx.page.evaluate(() => state.feeding_hints?.e091_plow ?? null);
  const control = await ctx.page.locator("#e091Plow").count();
  assert.ok(hint === true || control > 0,
    "the Web feeding form offers the E091 pay-1-food plow option when Joinery is available");
  assert.deepEqual(errors, []);
});
