"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E059 刃付き櫛 (Comb and Cutter): cost 1 wood. Each time the owner uses Day
// Laborer, gain 1 food per sheep on the Sheep Market accumulation space (max 4).
test("E059: using Day Laborer gains 1 food per sheep on the Sheep Market", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E059", "E2E_SETUP_E059"],
    definitions: {E2E_SETUP_E059: richOccupation("E2E_SETUP_E059")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E059"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E059");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E059") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E059");
  assert.ok(owner(view).played_cards.includes("E059"));

  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1,
    idle, 800);
  const sheep = view.public.animal_accumulations.sheep_market;
  const expected = Math.min(sheep, 4);
  const before = owner(view).supply.food;
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  const acted = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(acted.ok, true, acted.text);
  assert.equal(owner(acted.view).supply.food, before + 2 + expected,
    `gains 2 base food plus ${expected} for the ${sheep} sheep on the market`);
  void animalCount;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E059"));
  });
  assert.deepEqual(errors, []);
});
