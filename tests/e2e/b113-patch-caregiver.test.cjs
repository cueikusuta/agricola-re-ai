"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B113's on-play choice ("pay 1 food for 1 grain or 3 food
// for 1 vegetable, or decline") is a PendingKind::GainResourceChoice that has
// no Web renderer. Playing B113 from the browser resolves it with the
// headless default (decline): only the Lessons food fee is charged and the
// purchase choice never appears.
test("B113: Patch Caregiver offers the grain/vegetable purchase choice in the browser", {
  timeout: 180000,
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
  assert.ok(view.decision, "the browser must offer B113's grain/vegetable purchase choice");
  if (view.decision) {
    const grainButton = page.locator("#actions").getByRole("button", {name: /小麦1/}).first();
    const resolved = await ctx.uiPost("/api/decision", () => grainButton.click());
    const final = resolved.view.public.players[0];
    assert.ok(final.played_cards.includes("B113"));
    assert.equal(final.supply.food, before.food - 2,
      "1 food paid for the occupation fee and 1 food for grain");
    assert.equal(final.supply.grain, before.grain + 1, "+1 grain");
  }
  assert.deepEqual(errors, []);
});


test("B113: declining the purchase still plays the occupation once", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B113_DECLINE", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B113", "E2E_SETUP_B113_DECLINE"],
    definitions: {E2E_SETUP_B113_DECLINE: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B113_DECLINE");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const before = {...view.public.players[0].supply};
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("B113");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.decision?.type, "b113_purchase");
  const decline = page.locator("#actions").getByRole("button", {name: "辞退する", exact: true});
  const resolved = await ctx.uiPost("/api/decision", () => decline.click());
  assert.equal(resolved.ok, true, resolved.text);
  const final = resolved.view.public.players[0];
  assert.equal(resolved.view.decision, null, "declining must not re-open the B113 offer");
  assert.ok(final.played_cards.includes("B113"), "the occupation is played after declining");
  assert.equal(final.supply.food, before.food - 1, "only the Lessons occupation fee is paid");
  assert.equal(final.supply.grain, before.grain, "no grain is bought");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B113"));
  });
  assert.deepEqual(errors, []);
});
