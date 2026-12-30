"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B113's on-play choice ("pay 1 food for 1 grain or 3 food
// for 1 vegetable, or decline") is a PendingKind::GainResourceChoice that has
// no Web renderer. Playing B113 from the browser resolves it with the
// headless default (decline): only the Lessons food fee is charged and the
// purchase choice never appears.
test("B113: Patch Caregiver offers the grain/vegetable purchase choice in the browser", {
  timeout: 180000,
  todo: "the on-play B113 purchase choice is auto-declined (decision is null, no grain/vegetable gained)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B113", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B113", "E2E_SETUP_B113"],
    definitions: {E2E_SETUP_B113: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B113");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const before = {...view.public.players[0].supply};
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("B113");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("B113"));
  assert.ok(view.decision, "the browser must offer B113's grain/vegetable purchase choice");
  if (view.decision) {
    const grainButton = page.locator("#actions").getByRole("button", {name: /小麦1/}).first();
    const resolved = await ctx.uiPost("/api/decision", () => grainButton.click());
    const after = resolved.public.players[0].supply;
    assert.equal(after.food, before.food - 1, "1 food paid for grain");
    assert.equal(after.grain, before.grain + 1, "+1 grain");
  }
  assert.deepEqual(errors, []);
});
