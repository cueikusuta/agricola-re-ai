"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B141: Field Caretaker offers the optional clay-for-grain exchange when played", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B141", {food: 20, clay: 5});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B141", "E2E_SETUP_B141"],
    definitions: {E2E_SETUP_B141: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B141");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const grainBefore = view.public.players[0].supply.grain;
  const clayBefore = view.public.players[0].supply.clay;
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("B141");
  await page.locator("#b141Choice").selectOption("1");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes("B141"));
  assert.equal(view.public.players[0].supply.grain, grainBefore + 2, "the 1 clay option grants 2 grain");
  assert.equal(view.public.players[0].supply.clay, clayBefore - 1, "1 clay was paid for the exchange");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B141"));
    assert.equal(loaded.public.players[0].supply.grain, grainBefore + 2);
  });
  assert.deepEqual(errors, []);
});
